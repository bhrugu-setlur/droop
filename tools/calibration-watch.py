#!/usr/bin/env python3
"""Read-only calibration observer, invoked once a minute by a macOS LaunchAgent.

State and alerts live outside the measured checkout. No simulator is started,
stopped or signalled. Acknowledgement is saved only after the alert is dismissed.
"""
import argparse
import datetime
import fcntl
import json
import os
from pathlib import Path
import subprocess


ALERT_SCRIPT = '''on run argv
    activate
    beep
    display dialog (item 2 of argv) with title (item 1 of argv) buttons {"Acknowledge"} default button "Acknowledge" with icon caution
end run
'''


def read_json(path):
    return json.loads(Path(path).read_text())


def save(path, value):
    path = Path(path)
    temporary = path.with_suffix('.tmp')
    with temporary.open('w') as stream:
        json.dump(value, stream, indent=2)
        stream.write('\n')
        stream.flush()
        os.fsync(stream.fileno())
    temporary.replace(path)


def now():
    return datetime.datetime.now(datetime.timezone.utc).isoformat()


def process_identity(pid):
    result = subprocess.run(
        ['/bin/ps', '-ww', '-p', str(int(pid)), '-o', 'lstart=', '-o', 'command='],
        capture_output=True, text=True, timeout=10, env={**os.environ, 'LC_ALL': 'C'},
    )
    if result.returncode == 1 and not result.stdout.strip():
        return None
    result.check_returncode()
    return result.stdout.strip() or None


def result_alert(config, completion):
    """Exit zero alone is not success: require candidate and every case validated."""
    summary_path = Path(config['summary'])
    summary = read_json(summary_path)
    if config.get('diagnostic_pilot'):
        cases = summary.get('cases', [])
        expected = {tuple(case) for case in config['selected_conditions']}
        actual = {(case.get('event'), case.get('slew'), case.get('load')) for case in cases}
        passed = (summary.get('diagnostic_only') is True
                  and not summary.get('stopped') and summary.get('error') is None
                  and summary.get('completed_simulations') == config['conditions'] * 9
                  and summary.get('validated_conditions') == config['conditions']
                  and len(cases) == config['conditions'] and actual == expected
                  and all(case.get('state') == 'validated'
                          and case.get('breakpoint_guard_override_s') == config['guard_override_s']
                          for case in cases))
        return {'kind': 'pilot_passed' if passed else 'pilot_failed', 'message':
                f"Local pilot finished: {summary.get('validated_conditions', 0)} of "
                f"{config['conditions']} conditions validated.\n"
                + ('The selected pilot passed; the full calibration has not been restarted.'
                   if passed else 'The pilot failed or stopped early. Inspect its results before changing the calibration.')}
    for key in ('attempt_label', 'input_manifest_sha256', 'profile_sha256'):
        if summary.get(key) != config[key]:
            raise ValueError('Terminal summary identity mismatch: ' + key)
    if completion is not None and completion.get('attempt_label') != config['attempt_label']:
        raise ValueError('Completion identity mismatch')
    outcome = summary.get('outcome')
    if outcome != 'candidate':
        return {'kind': 'failed', 'message':
                f"Calibration stopped: {outcome}.\nDetails: {summary.get('failure')}\n"
                'No successful calibration is claimed.'}
    if completion is not None and completion.get('exit_code') != 0:
        return {'kind': 'failed', 'message': 'The runner exited with an error despite a candidate summary.'}
    entries = summary.get('cases', [])
    if (len(entries) != config['conditions'] or not summary.get('library')
            or summary.get('failure') is not None):
        raise ValueError('Candidate summary is incomplete')
    paths = set()
    for entry in entries:
        relative = Path(entry['path'])
        if relative.is_absolute() or '..' in relative.parts or relative.parts[0] != 'cases':
            raise ValueError('Unexpected case path')
        if str(relative) in paths:
            raise ValueError('Duplicate case path')
        paths.add(str(relative))
        case = read_json(summary_path.parent / relative)
        if (case.get('case', {}).get('state') != 'validated'
                or case.get('reference') is None
                or case['case'].get('case_id') != entry.get('case_id')):
            raise ValueError('Candidate contains an unvalidated or mismatched case')
    return {'kind': 'candidate', 'message':
            f"Calibration completed: all {len(entries):,} conditions validated.\n"
            'A candidate library is ready for review and archival.\n'
            'Held-out acceptance and model accuracy are not yet established.'}


def observe(config, state, identity):
    """Two absent observations allow terminal files to finish before alerting."""
    attempt = Path(config['attempt_directory'])
    completion_path = attempt / 'runner-completion.json'
    if identity == config['runner_identity'] and not completion_path.exists():
        state['absent_checks'] = 0
        return None
    state['absent_checks'] = state.get('absent_checks', 0) + 1
    if state['absent_checks'] < 2:
        return None
    completion = read_json(completion_path) if completion_path.exists() else None
    if Path(config['summary']).exists():
        return result_alert(config, completion)
    return {'kind': 'stopped', 'message':
            'The calibration runner stopped without a complete result.\n'
            f"Completion record: {completion}\n"
            'The run needs inspection; it has not been restarted.'}


def show_alert(title, message):
    # No shell interpolation; a dismissed dialog is the delivery acknowledgement.
    result = subprocess.run(
        ['/usr/bin/osascript', '-e', ALERT_SCRIPT, title, message],
        capture_output=True, text=True,
    )
    if result.returncode != 0 or 'Acknowledge' not in result.stdout:
        raise RuntimeError('Alert not acknowledged: ' + result.stderr[:500])


def test_alert(state_path, notify=show_alert):
    receipt = state_path.parent / 'test-alert-acknowledged.json'
    if receipt.exists():
        return
    notify('Droop calibration monitor — TEST',
           'This is a test of run alerts, not a run failure.\n\n'
           'The monitor will alert here if calibration completes or stops.\n'
           'Click Acknowledge to confirm this alert reached you.')
    save(receipt, {'at_utc': now()})


def tick(config, state_path, notify=show_alert, identity_reader=process_identity):
    state = read_json(state_path) if state_path.exists() else {}
    if state.get('finished'):
        return
    state['last_checked_at_utc'] = now()
    try:
        alert = observe(config, state, identity_reader(config['runner_pid']))
        state.pop('read_error_count', None)
    except (OSError, ValueError, KeyError, TypeError, IndexError, subprocess.SubprocessError) as error:
        # Retry partial terminal writes; persistently unreadable evidence must alert.
        state['read_error_count'] = state.get('read_error_count', 0) + 1
        state['last_error'] = str(error)
        alert = ({'kind': 'monitor_error', 'message':
                  'The run monitor cannot reliably determine the calibration result.\n'
                  + str(error)[:500] + '\nPlease inspect the run.'}
                 if state['read_error_count'] >= 3 else None)
    if alert is None:
        state['status'] = 'watching'
        save(state_path, state)
        return
    if alert == state.get('acknowledged_alert'):
        # Continue observing after a monitoring error without repeating that alert.
        state['status'] = 'watching_after_acknowledgement'
        save(state_path, state)
        return
    state['status'] = 'awaiting_acknowledgement'
    state['alert'] = alert
    save(state_path, state)
    title = 'Droop calibration: ' + alert['kind'].replace('_', ' ')
    message = config['attempt_label'] + '\n\n' + alert['message']
    try:
        notify(title, message)
    except (OSError, RuntimeError) as error:
        state['delivery_error'] = str(error)
        save(state_path, state)
        raise
    state['acknowledged_at_utc'] = now()
    state['acknowledged_alert'] = alert
    state['status'] = 'acknowledged'
    # A monitoring error is not terminal; keep checking after the user sees it.
    state['finished'] = alert['kind'] != 'monitor_error'
    save(state_path, state)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--config', type=Path, required=True)
    parser.add_argument('--test-alert', action='store_true')
    args = parser.parse_args()
    config = read_json(args.config)
    state_path = Path(config['state'])
    # Protect against concurrent manual and launchd invocations, including an open dialog.
    with state_path.with_suffix('.lock').open('a') as lock:
        try:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            return
        if args.test_alert:
            test_alert(state_path)
        else:
            tick(config, state_path)


if __name__ == '__main__':
    main()
