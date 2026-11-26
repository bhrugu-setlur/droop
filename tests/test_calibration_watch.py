import importlib.util
import json
from pathlib import Path
import tempfile
import unittest

spec = importlib.util.spec_from_file_location('watch', Path(__file__).parents[1] / 'tools/calibration-watch.py')
watch = importlib.util.module_from_spec(spec)
spec.loader.exec_module(watch)


class WatchTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.config = dict(attempt_directory=str(self.root), summary=str(self.root/'summary.json'),
                           conditions=1, attempt_label='test', input_manifest_sha256='manifest',
                           profile_sha256='profile', runner_pid=123, runner_identity='original')
        self.state = self.root/'state.json'
        self.alerts = []

    def tick(self, identity=None, notify=None):
        watch.tick(self.config, self.state, notify or (lambda *args: self.alerts.append(args)),
                   lambda pid: identity)

    def terminal(self, outcome='candidate', reference=True, exit_code=0):
        case_id = {'event': 1}
        (self.root/'cases').mkdir()
        watch.save(self.root/'cases/a.json', {'case': {'state': 'validated', 'case_id': case_id},
                                             'reference': {} if reference else None})
        watch.save(self.root/'summary.json', dict(attempt_label='test',
            input_manifest_sha256='manifest', profile_sha256='profile', outcome=outcome,
            failure=None, library={'chunks': [1]}, cases=[{'path': 'cases/a.json', 'case_id': case_id}]))
        watch.save(self.root/'runner-completion.json', {'attempt_label': 'test', 'exit_code': exit_code})

    def test_running_and_sleep_gap_do_not_alert(self):
        self.tick('original')
        self.tick('original')
        self.assertFalse(self.alerts)

    def test_disappearance_or_reused_pid_alerts(self):
        self.tick('other-process')
        self.assertFalse(self.alerts)
        self.tick('other-process')
        self.assertIn('stopped', self.alerts[0][0])

    def test_candidate_requires_cases_and_acknowledges_once(self):
        self.terminal()
        self.tick(); self.tick(); self.tick()
        self.assertEqual(len(self.alerts), 1)
        self.assertIn('candidate', self.alerts[0][0])

    def test_exit_zero_blocked_is_failure(self):
        self.terminal(outcome='blocked')
        self.tick(); self.tick()
        self.assertIn('failed', self.alerts[0][0])

    def test_null_reference_cannot_be_success(self):
        self.terminal(reference=False)
        for _ in range(4): self.tick()
        self.assertIn('monitor error', self.alerts[0][0])

    def test_nonzero_candidate_is_failure(self):
        self.terminal(exit_code=1)
        self.tick(); self.tick()
        self.assertIn('failed', self.alerts[0][0])

    def test_incomplete_json_retries_then_alerts(self):
        (self.root/'runner-completion.json').write_text('{')
        for _ in range(4): self.tick()
        self.assertIn('monitor error', self.alerts[0][0])

    def test_delivery_failure_is_retried(self):
        self.tick()
        def fail(*args): raise RuntimeError('delivery failed')
        with self.assertRaises(RuntimeError): self.tick(notify=fail)
        self.assertFalse(watch.read_json(self.state).get('finished', False))
        self.tick()
        self.assertEqual(len(self.alerts), 1)

    def test_partial_publication_can_recover(self):
        self.tick()
        self.terminal()
        self.tick()
        self.assertIn('candidate', self.alerts[0][0])

    def test_acknowledged_test_alert_never_repeats(self):
        notify = lambda *args: self.alerts.append(args)
        watch.test_alert(self.state, notify)
        watch.test_alert(self.state, notify)
        self.assertEqual(len(self.alerts), 1)

    def test_acknowledged_monitor_error_does_not_repeat_but_recovers(self):
        (self.root/'runner-completion.json').write_text('{')
        for _ in range(8): self.tick()
        self.assertEqual(len(self.alerts), 1)
        self.terminal()
        self.tick()
        self.assertEqual(len(self.alerts), 2)
        self.assertIn('candidate', self.alerts[-1][0])

    def test_pilot_success_and_incomplete_result(self):
        self.config.update(diagnostic_pilot=True, selected_conditions=[[5, 3, 2]],
                           guard_override_s=1e-14)
        summary = dict(diagnostic_only=True, completed_simulations=9, validated_conditions=1,
                       stopped=False, error=None,
                       cases=[dict(event=5, slew=3, load=2, state='validated',
                                   breakpoint_guard_override_s=1e-14)])
        watch.save(self.root/'summary.json', summary)
        self.assertEqual(watch.result_alert(self.config, None)['kind'], 'pilot_passed')
        summary['cases'][0]['load'] = 4
        watch.save(self.root/'summary.json', summary)
        self.assertEqual(watch.result_alert(self.config, None)['kind'], 'pilot_failed')
        summary['cases'][0]['load'] = 2
        summary['stopped'] = True
        watch.save(self.root/'summary.json', summary)
        self.assertEqual(watch.result_alert(self.config, None)['kind'], 'pilot_failed')


if __name__ == '__main__':
    unittest.main()
