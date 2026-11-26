#!/usr/bin/env python3
"""Preserve interrupted calibration evidence using pinned, reviewed capture helpers.

Never launches or resumes native work. Existing frozen helpers and produced files
stay untouched. Captures remain private until independent evidence review.
"""
import argparse
import hashlib
import json
import math
import os
from pathlib import Path
import sys
import types

ANCHOR_SHA256 = '85f2a695fda03cff9e897a7e7c7b85d0186371f8fca991334f5d8d3c0a89dc06'


def classify_terminal(summary_bytes, completion, validate_terminal, review):
    """A missing or untrusted terminal never becomes a scientific verdict."""
    code = completion['exit_code']
    elapsed = completion['elapsed_s']
    if (type(code) is not int or isinstance(elapsed, bool)
            or not isinstance(elapsed, (int, float)) or not math.isfinite(elapsed)
            or elapsed <= 0
            or completion['wall_clock'] != 'macOS CLOCK_MONOTONIC_RAW (sleep-inclusive)'):
        raise ValueError('invalid runner completion record')
    state = {'normal_terminal': False, 'scientific_outcome': None,
             'exit_code': code, 'signal': -code if code < 0 else None,
             'elapsed_s': elapsed, 'terminal_present': summary_bytes is not None,
             'candidate_is_not_held_out_acceptance': True,
             'independent_evidence_review_pending': True,
             'held_out_references_authorized': False}
    if summary_bytes is None:
        state['classification'] = 'interrupted_without_scientific_terminal'
        return state
    state['terminal_sha256'] = hashlib.sha256(summary_bytes).hexdigest()
    if code != 0:
        state['classification'] = 'abnormal_exit_with_untrusted_terminal'
        return state
    try:
        summary = json.loads(summary_bytes)
        outcome = validate_terminal(summary, completion, review)
    except (AssertionError, ValueError, KeyError, TypeError):
        state['classification'] = 'untrusted_scientific_terminal'
        return state
    state.update(normal_terminal=True, scientific_outcome=outcome,
                 classification='normal_scientific_terminal')
    return state


def capture_interrupted(follow, destination):
    """Clone and hash all closed files, including partial calls/empty folders."""
    op = follow.op
    op.check_binding()
    completion = json.loads(op.regular(op.ATTEMPT / 'runner-completion.json'))
    owned = op.BUILD / 'scratch/cell-current' / op.LABEL
    native = op.BUILD / 'scratch/cell-current-native-runs' / op.LABEL
    if completion.get('label') != op.LABEL:
        raise ValueError('runner completion label mismatch')
    destination = destination.absolute()
    originals = [owned.absolute(), native.absolute(), op.ATTEMPT.absolute()]
    if any(destination == root or destination in root.parents or root in destination.parents
           for root in originals):
        raise ValueError('capture destination overlaps original evidence')
    follow.inactive([owned, native])
    try:
        terminal = op.regular(owned / 'summary.json')
    except FileNotFoundError:
        terminal = None
    interpretation = classify_terminal(terminal, completion, follow.validate_terminal,
                                       json.loads(op.regular(op.HANDOFF / 'review-record.json')))
    if interpretation['normal_terminal']:
        raise ValueError('normal terminal requires the frozen normal follow-through')
    # Exclusive destination and retained descriptors prevent overwrites or path
    # following. The frozen copy primitive uses APFS clones, never hard links.
    with follow.c.anchor.ArchiveAnchor(destination.parent) as parent:
        os.mkdir(destination.name, mode=0o700, dir_fd=parent.descriptor)
        expected_root = os.stat(destination.name, dir_fd=parent.descriptor, follow_symlinks=False)
    with follow.c.anchor.ArchiveAnchor(destination) as dest:
        opened_root = os.fstat(dest.descriptor)
        if (opened_root.st_dev, opened_root.st_ino) != (expected_root.st_dev, expected_root.st_ino):
            raise ValueError('capture root replaced')
        identities = {}
        inventories = {}
        roots = {}
        for prefix, root in [('attempt', owned), ('native', native), ('operator', op.ATTEMPT)]:
            with follow.c.anchor.ArchiveAnchor(root) as original:
                info = os.fstat(original.descriptor)
                roots[prefix] = {'device': info.st_dev, 'inode': info.st_ino}
            inventories[prefix] = follow.copy_tree(root, dest, prefix, identities)
        manifest = json.loads(op.regular(op.BUILD / op.MANIFEST))
        for row in manifest['sources']:
            relative = row['relative_path']
            target = 'sources/' + relative
            identities[target] = follow.c.copy(op.SOURCE / relative, dest, target)
            if identities[target]['sha256'] != row['sha256']:
                raise ValueError('captured source identity mismatch')
        pairs = [(op.BUILD / op.MANIFEST, 'input-manifest.json'),
                 (op.BUILD / op.PROFILE, 'reference-profile.json')]
        protocol = json.loads(op.regular(op.HANDOFF / 'calibration-protocol.json'))
        names = set(protocol['helpers']) | {
            'calibration-protocol.json', 'final-admission-binding.json',
            'review-record.json', 'independent-final-admission-review.md',
            'launchd-execution-start.json', 'launchd-execution-error.json',
            'calibration-supervisor-stdout.log', 'calibration-supervisor-stderr.log',
            'build-identity.json', 'user-full-calibration-authorization.json',
            'user-qualification-authorization.json'}
        pairs.extend((op.HANDOFF / name, 'handoff/' + name) for name in sorted(names))
        for source, target in pairs:
            identities[target] = follow.c.copy(source, dest, target)
        follow.inactive([owned, native])
        op.check_binding()
        for prefix, root in [('attempt', owned), ('native', native), ('operator', op.ATTEMPT)]:
            with follow.c.anchor.ArchiveAnchor(root) as original:
                info = os.fstat(original.descriptor)
                if roots[prefix] != {'device': info.st_dev, 'inode': info.st_ino}:
                    raise ValueError('original evidence root replaced')
        dest.save('scientific-terminal-interpretation.json', interpretation)
        dest.save('captured-file-identities.json', identities)
        dest.save('original-owned-native-inventories.json', inventories)
        dest.save('capture-complete.json', {
            'passed': True, 'classification': interpretation['classification'],
            'scientific_outcome': None, 'all_original_files_retained': True,
            'empty_directories_retained': True, 'original_root_identities': roots,
            'private_capture_only': True, 'independent_evidence_review_pending': True,
            'native_calls_launched': 0, 'strict_replay_run': False,
            'frozen_helpers_modified': False})
        expected = set(identities) | {'scientific-terminal-interpretation.json',
                   'captured-file-identities.json', 'original-owned-native-inventories.json',
                   'capture-complete.json'}
        if set(follow.c.inventory(dest)) != expected:
            raise ValueError('capture inventory mismatch')
    follow.inactive([owned, native])
    return interpretation


def load_exact(name, path, data):
    module = types.ModuleType(name)
    module.__file__ = str(path)
    sys.modules[name] = module
    exec(compile(data, str(path), 'exec'), module.__dict__)
    return module


def require_runtime():
    if not callable(getattr(hashlib, 'file_digest', None)):
        raise RuntimeError('capture requires Python 3.11 or newer for the retained hash primitive')


def main():
    require_runtime()
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--anchor', type=Path, required=True)
    parser.add_argument('--handoff', type=Path, required=True)
    parser.add_argument('--operator-sha256', required=True)
    parser.add_argument('--completion-sha256', required=True)
    parser.add_argument('--capture', type=Path, required=True)
    args = parser.parse_args()
    anchor_bytes = args.anchor.read_bytes()
    if hashlib.sha256(anchor_bytes).hexdigest() != ANCHOR_SHA256:
        raise ValueError('retained anchor identity mismatch')
    anchor = load_exact('interrupted_capture_anchor', args.anchor, anchor_bytes)
    with anchor.ArchiveAnchor(args.handoff) as handoff:
        data = handoff.read('calibration_operator.py')
        if hashlib.sha256(data).hexdigest() != args.operator_sha256:
            raise ValueError('operator identity mismatch')
        load_exact('calibration_operator', args.handoff / 'calibration_operator.py', data)
        data = handoff.read('complete_calibration.py')
        if hashlib.sha256(data).hexdigest() != args.completion_sha256:
            raise ValueError('completion helper identity mismatch')
        follow = load_exact('interrupted_capture_follow', args.handoff / 'complete_calibration.py', data)
    result = capture_interrupted(follow, args.capture)
    print(json.dumps(result, sort_keys=True), flush=True)


if __name__ == '__main__':
    main()
