"""Explicitly authorized, bounded diagnostic. Never creates official admission records."""
from pathlib import Path
import concurrent.futures
import datetime
import hashlib
import json
import os
import signal
import subprocess
import sys
import threading
import time
from directory_budget import directory_bytes

CAPS = {'stdout.txt': 1048576, 'stderr.txt': 1048576, 'trace.raw': 16777216}


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def write(path, value):
    with path.open('x') as stream:
        json.dump(value, stream, indent=2)
        stream.write('\n')


def bounded_process(argv, directory, env, deadline, stop, timeout=120, caps=CAPS):
    """Only terminate the process group created by this invocation."""
    start = time.monotonic()
    if stop.is_set() or start >= deadline:
        return {'exit_code': None, 'seconds': 0, 'resource_failure': 'pilot stopped before launch'}
    failure = None
    with (directory / 'stdout.txt').open('xb') as stdout, (directory / 'stderr.txt').open('xb') as stderr:
        child = subprocess.Popen(argv, cwd=directory, env=env, stdout=stdout, stderr=stderr, start_new_session=True)
        while child.poll() is None:
            now = time.monotonic()
            if stop.is_set():
                failure = 'pilot cancellation'
            elif now >= deadline:
                failure = '30 awake-minute diagnostic budget'
            elif now - start >= timeout:
                failure = 'child timeout'
            for name, cap in caps.items():
                path = directory / name
                if path.exists() and path.stat().st_size > cap:
                    failure = name + ' byte cap'
            if failure:
                try:
                    os.killpg(child.pid, signal.SIGTERM)
                except ProcessLookupError:
                    pass
                try:
                    child.wait(timeout=2)
                except subprocess.TimeoutExpired:
                    os.killpg(child.pid, signal.SIGKILL)
                    child.wait(timeout=10)
                break
            time.sleep(0.05)
    # Fast exits must still satisfy the caps.
    for name, cap in caps.items():
        path = directory / name
        if path.exists() and path.stat().st_size > cap:
            failure = name + ' byte cap'
    if failure:
        stop.set()
    return {'exit_code': child.returncode, 'seconds': round(time.monotonic() - start, 3), 'resource_failure': failure}


def main():
    os.nice(10)
    out = Path(__file__).resolve().parent
    dev, executable, verifier = map(Path, sys.argv[1:])
    data = out / 'data'
    identity = json.loads((out / 'identities.json').read_text())
    frozen = json.loads((out / 'frozen-hashes.json').read_text())
    for name, digest in frozen.items():
        assert sha(out / name) == digest, name
    assert sha(executable) == identity['ngspice_sha256']
    assert sha(verifier) == identity['verifier_sha256']
    for name, digest in identity['development_files'].items():
        assert sha(dev / name) == digest, name
    rows = json.loads((data / 'matrix.json').read_text())
    assert len(rows) == 747
    assert [(r['event'], r['slew'], r['load']) for r in rows[::9]] == [tuple(c) for c in json.loads((out / 'selection.json').read_text())['conditions']]
    start = time.monotonic()
    deadline = start + 3600
    write(out / 'execution-started.json', {'utc': datetime.datetime.now(datetime.timezone.utc).isoformat(), 'pid': os.getpid()})
    stop = threading.Event()
    for sig in (signal.SIGTERM, signal.SIGINT):
        signal.signal(sig, lambda *_: stop.set())
    results, cases = [], []
    monitor_done = threading.Event()
    budget_failure = []
    def monitor_budget():
        while not monitor_done.wait(0.5):
            try:
                used = directory_bytes(out)
                if used > 12 * 1024**3:
                    budget_failure.append('12 GiB pilot directory cap')
                    stop.set()
                    return
            except Exception as exc:
                budget_failure.append(f'budget monitor: {exc}')
                stop.set()
                return
    monitor = threading.Thread(target=monitor_budget, daemon=True)
    monitor.start()

    def run(row):
        directory = data / row['name']
        assert sha(directory / 'deck.cir') == row['deck_sha256']
        assert (directory / 'sources').is_symlink()
        assert (directory / 'sources').readlink().as_posix() == '../../sources'
        assert (directory / 'sources').resolve() == (data / 'sources').resolve()
        for name, digest in identity['source_files'].items():
            assert sha(directory / 'sources' / name) == digest
        env = {'PATH': '/usr/bin:/bin', 'HOME': str(directory / 'home'), 'TMPDIR': str(directory / 'tmp'), 'LC_ALL': 'C', 'LANG': 'C'}
        result = {**row, **bounded_process([str(executable), '-n', '-D', 'ngbehavior=hsa', '-b', 'deck.cir'], directory, env, deadline, stop)}
        if result['resource_failure']:
            stop.set()
        for name in ('deck.cir', 'stdout.txt', 'stderr.txt', 'trace.raw'):
            if (directory / name).is_file():
                result[name + '_sha256'] = sha(directory / name)
                result[name + '_bytes'] = (directory / name).stat().st_size
        write(directory / 'execution.json', result)
        print(row['name'], result['exit_code'], result['seconds'], result['resource_failure'], flush=True)
        return result

    error = None
    try:
        with concurrent.futures.ThreadPoolExecutor(max_workers=2) as pool:
            for offset in range(0, 747, 9):
                if stop.is_set() or time.monotonic() >= deadline:
                    break
                group = rows[offset:offset + 9]
                completed = list(pool.map(run, group))
                results.extend(completed)
                if stop.is_set():
                    break
                bad = [r for r in completed if r['exit_code'] != 0 or not (data / r['name'] / 'trace.raw').is_file()]
                if bad:
                    row = group[0]
                    cases.append({'event': row['event'], 'slew': row['slew'], 'load': row['load'],
                                  'state': 'process_failure', 'profile_relative_tolerance': 1e-6,
                                  'breakpoint_guard_override_s': 8e-14,
                                  'failed_calls': [r['name'] for r in bad]})
                    print('CONDITION', (row['event'], row['slew'], row['load']), 'process_failure', flush=True)
                    continue
                for row in group:
                    directory = data / row['name']
                    inv = data / 'invocations/calibration' / f"event-{row['event']:02}-{row['kind']}-slew-{row['slew']}-load-{row['load']}"
                    inv.mkdir(parents=True, exist_ok=True)
                    write(inv / f"level-{row['level']}.json", {'deck_sha256': row['deck_sha256'], 'diagnostic_only': True})
                    for stream in ('stdout', 'stderr'):
                        target = inv / f"level-{row['level']}.{stream}.txt"
                        os.link(directory / (stream + '.txt'), target)
                row = group[0]
                key = f"{row['event']}:{row['slew']}:{row['load']}"
                case_dir = out / 'cases' / f"event-{row['event']:02}-slew-{row['slew']}-load-{row['load']}"
                case_dir.mkdir(parents=True)
                env = {'PATH': '/usr/bin:/bin', 'LC_ALL': 'C', 'LANG': 'C',
                       'POWERSCOPE_REPLAY_INPUTS': str(out / 'input-manifest.json'),
                       'POWERSCOPE_REPLAY_PROFILE': str(out / 'profile.json'),
                       'POWERSCOPE_REPLAY_ATTEMPT': str(data),
                       'POWERSCOPE_REPLAY_ARCHIVE_GRID': 'same',
                       'POWERSCOPE_REPLAY_GUARD_OVERRIDE': '8e-14',
                       'POWERSCOPE_REPLAY_CHARGE_OVERRIDE': '2e-22',
                       'POWERSCOPE_REPLAY_CONDITIONS': key,
                       'POWERSCOPE_REPLAY_OUTPUT': str(case_dir / 'result.jsonl')}
                checked = bounded_process([str(verifier), '--exact', 'cell_current::workflow::saved_replay::replay_saved_calibration_conditions', '--ignored', '--nocapture'], case_dir, env, deadline, stop, timeout=90)
                assert checked['exit_code'] == 0 and not checked['resource_failure'], checked
                case = [json.loads(line) for line in (case_dir / 'result.jsonl').read_text().splitlines()]
                assert len(case) == 1 and (case[0]['event'], case[0]['slew'], case[0]['load']) == (row['event'], row['slew'], row['load'])
                assert case[0]['breakpoint_guard_override_s'] == 8e-14
                assert case[0].get('integration_order_override') is None
                assert case[0]['charge_override_c'] == 2e-22
                cases.extend(case)
                print('CONDITION', key, case[0]['state'], case[0].get('failures', case[0].get('reason')), flush=True)
                # Numerical failures are collected, exactly as in the approved profile.
        for name, digest in frozen.items():
            assert sha(out / name) == digest, name
        assert sha(executable) == identity['ngspice_sha256']
        assert sha(verifier) == identity['verifier_sha256']
        for row in rows:
            link = data / row['name'] / 'sources'
            assert link.is_symlink() and link.readlink().as_posix() == '../../sources'
        for name, digest in identity['development_files'].items():
            assert sha(dev / name) == digest, name
    except Exception as exc:
        stop.set()
        error = f'{type(exc).__name__}: {exc}'
        raise
    finally:
        monitor_done.set()
        monitor.join(timeout=2)
        if budget_failure and error is None:
            error = budget_failure[0]
        write(out / 'execution.json', results)
        write(out / 'summary.json', {'diagnostic_only': True, 'completed_simulations': sum(r['exit_code'] == 0 and not r['resource_failure'] for r in results), 'planned_simulations': 747, 'conditions_checked': len(cases), 'validated_conditions': sum(c['state'] == 'validated' for c in cases), 'cases': cases, 'awake_seconds': round(time.monotonic() - start, 3), 'stopped': stop.is_set() or len(results) != len(rows), 'error': error, 'utc': datetime.datetime.now(datetime.timezone.utc).isoformat()})
        print('PILOT FINISHED', len(cases), 'conditions checked;', error, flush=True)


if __name__ == '__main__':
    main()
