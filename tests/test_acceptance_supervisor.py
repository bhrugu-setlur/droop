"""Synthetic processes, clocks, pipes and private temporary files only."""
import importlib.util
import io
import json
import os
from pathlib import Path
import signal
import subprocess
import tempfile
import unittest
from unittest.mock import Mock, patch

spec=importlib.util.spec_from_file_location('acceptance_supervisor',Path(__file__).resolve().parents[1]/'tools'/'acceptance_supervisor.py')
job=importlib.util.module_from_spec(spec)
spec.loader.exec_module(job)


class FakeProcess:
    def __init__(self,pid=123,code=None,out=b'',err=b''):
        self.pid=pid
        self.returncode=code
        self.stdout=io.BytesIO(out)
        self.stderr=io.BytesIO(err)
        self.terminated=0
        self.killed=0
        self.waited=0
    def poll(self):
        return self.returncode
    def terminate(self):
        self.terminated+=1
        self.returncode=-signal.SIGTERM
    def kill(self):
        self.killed+=1
        self.returncode=-signal.SIGKILL
    def wait(self,**kwargs):
        self.waited+=1
        return self.returncode


class FakeOwned:
    instances=[]
    on_exit=None
    close_error=False
    def __init__(self,child):
        self.child=child
        self.closed=False
        self.instances.append(self)
    def exited(self):
        if type(self).on_exit:
            return type(self).on_exit()
        return True
    def close(self):
        if type(self).close_error:
            raise job.CleanupUnverified('synthetic inspection failed')
        self.closed=True
        self.child.returncode=0
        return 0


class Safety(unittest.TestCase):
    def setUp(self):
        self.temp=tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root=Path(self.temp.name).resolve()
        self.p={k:k for k in ('executable','bundle','input_root','candidate','predictions','calibration_archive')}
        self.p.update(label='acceptance-software-only',build=str(self.root/'build'),timeout_s=90720,
            upstream_total_timeout_s=90,assertion_start_timeout_s=5,assertion_recheck_s=30,
            upstream_decisions_sha256='synthetic')
        directory=Path(self.p['build'])/'scratch/cell-current'/self.p['label']
        directory.mkdir(parents=True)
        path=directory/'summary.json'
        path.write_text(json.dumps(dict(attempt=self.p['label'],outcome='pass')))
        path.chmod(0o600)
        os.link(path,directory/'.powerscope-tmp-1')
        self.clock=[0.]
        self.wake=FakeProcess(100)
        self.child=FakeProcess(101)
        FakeOwned.instances=[]
        FakeOwned.on_exit=None
        FakeOwned.close_error=False

    def exercise(self,upstream=None,assertion=True):
        control=job.Control(90720,start=0)
        with patch.object(job,'wall',side_effect=lambda:self.clock[0]), \
             patch.object(job.subprocess,'Popen',side_effect=[self.wake,self.child]) as spawn, \
             patch.object(job,'assertion_observed',return_value=assertion), \
             patch.object(job,'checked_upstream',side_effect=upstream), \
             patch.object(job,'OwnedRunner',FakeOwned), \
             patch.object(job.time,'sleep',side_effect=lambda t:self.clock.__setitem__(0,self.clock[0]+t)):
            if assertion:
                job.execute(self.p,self.root,self.root/'protocol.json','synthetic',control)
            else:
                with self.assertRaises(RuntimeError):
                    job.execute(self.p,self.root,self.root/'protocol.json','synthetic',control)
            return spawn.call_count

    def test_complete_immediate_exit_checks_all_terminal_boundaries(self):
        self.assertEqual(self.exercise(),2)
        result=json.loads((self.root/'launchd-execution-complete.json').read_text())
        self.assertEqual(result['scientific_outcome'],'pass')
        self.assertTrue(result['independent_evidence_review_pending'])
        self.assertEqual(self.wake.terminated,1)
        self.assertEqual(self.wake.waited,1)

    def test_expired_upstream_phase_cannot_reach_runner_launch(self):
        def expire(*args):
            self.clock[0]=90721
        with self.assertRaises(RuntimeError):
            self.exercise(upstream=expire)
        self.assertEqual(len(FakeOwned.instances),0)
        self.assertEqual(self.wake.waited,1)
        self.assertFalse((self.root/'launchd-execution-complete.json').exists())

    def test_immediate_runner_exit_after_deadline_cannot_complete(self):
        def expire():
            self.clock[0]=90721
            return True
        FakeOwned.on_exit=expire
        with self.assertRaises(RuntimeError):
            self.exercise()
        self.assertFalse((self.root/'launchd-execution-complete.json').exists())

    def test_failed_assertion_startup_never_launches_runner(self):
        self.wake.returncode=17
        with self.assertRaises(RuntimeError):
            self.exercise()
        self.assertEqual(len(FakeOwned.instances),0)
        self.assertEqual(self.wake.waited,1)

    def test_live_helper_without_assertion_is_refused(self):
        self.assertEqual(self.exercise(assertion=False),1)
        self.assertEqual(len(FakeOwned.instances),0)
        self.assertEqual(self.wake.waited,1)

    def test_lost_assertion_during_work_cancels_and_closes_runner(self):
        def lose():
            self.wake.returncode=17
            return False
        FakeOwned.on_exit=lose
        with self.assertRaises(RuntimeError):
            self.exercise()
        self.assertTrue(FakeOwned.instances[0].closed)
        self.assertFalse((self.root/'launchd-execution-complete.json').exists())

    def test_immediate_exit_and_final_stream_overflow_cannot_complete(self):
        self.child.stdout=io.BytesIO(b'x'*(job.Capture.CAP+1))
        with self.assertRaises(RuntimeError):
            self.exercise()
        streams=json.loads((self.root/'runner-streams.json').read_text())['streams']
        self.assertTrue(streams[0]['overflow'])
        self.assertEqual(streams[0]['retained_bytes'],job.Capture.CAP+1)
        self.assertEqual((self.root/'runner-stdout.txt').stat().st_size,job.Capture.CAP+1)
        self.assertFalse((self.root/'launchd-execution-complete.json').exists())

    def test_large_final_burst_retention_is_bounded_and_truncation_explicit(self):
        self.child.stdout=io.BytesIO(b'x'*(job.Capture.CAP*2))
        with self.assertRaises(RuntimeError):
            self.exercise()
        row=json.loads((self.root/'runner-streams.json').read_text())['streams'][0]
        self.assertEqual(row['observed_bytes'],job.Capture.CAP*2)
        self.assertEqual(row['retained_bytes'],job.Capture.CAP+1)
        self.assertTrue(row['overflow'] and row['truncated'])

    def test_inspection_failure_still_closes_helper_and_retains_unverified_anchor(self):
        FakeOwned.close_error=True
        with patch.object(job,'hold_unverified') as hold:
            with self.assertRaises(RuntimeError):
                self.exercise()
        self.assertEqual(self.wake.waited,1)
        self.assertFalse(FakeOwned.instances[0].closed)
        self.assertEqual(self.child.waited,0)
        hold.assert_called_once()
        self.assertFalse((self.root/'runner-completion.json').exists())
        self.assertFalse((self.root/'launchd-execution-complete.json').exists())

    def test_real_owned_cleanup_inspection_failure_signals_only_exact_retained_pid(self):
        child=FakeProcess(555)
        with patch.object(job.os,'getsid',return_value=555):
            owned=job.OwnedRunner(child)
        clock=[0.]
        def tick():
            clock[0]+=.5
            return clock[0]
        with patch.object(job,'wall',side_effect=tick),patch.object(job.time,'sleep'), \
             patch.object(owned,'groups',side_effect=subprocess.TimeoutExpired('synthetic ps',2)), \
             patch.object(job.os,'kill') as kill,patch.object(job.os,'killpg') as group:
            with self.assertRaises(job.CleanupUnverified):
                owned.close()
        self.assertIn(((555,signal.SIGTERM),),[call.args and (call.args,) for call in kill.call_args_list])
        self.assertIn(((555,signal.SIGKILL),),[call.args and (call.args,) for call in kill.call_args_list])
        group.assert_not_called()
        self.assertFalse(owned.closed)
        self.assertEqual(child.waited,0)
        with patch.object(owned,'groups',return_value=set()),patch.object(owned,'exited',return_value=True),patch.object(job.os,'kill'):
            owned.close()
        self.assertTrue(owned.closed)
        self.assertEqual(child.waited,1)

    def test_record_write_failures_cannot_bypass_unverified_cleanup(self):
        original_save=job.save
        for boundary in ('runner-streams.json','launchd-execution-error.json'):
            with self.subTest(boundary=boundary):
                root=self.root/boundary
                root.mkdir()
                previous=self.root
                self.root=root
                self.wake=FakeProcess(100)
                self.child=FakeProcess(101)
                FakeOwned.close_error=True
                def fail_record(root,name,value):
                    if name==boundary:
                        raise OSError(28,'Synthetic full disk')
                    original_save(root,name,value)
                with patch.object(job,'save',side_effect=fail_record), \
                     patch.object(job,'hold_unverified') as hold:
                    with self.assertRaises((RuntimeError,OSError)):
                        self.exercise()
                hold.assert_called_once()
                self.assertFalse(FakeOwned.instances[-1].closed)
                self.assertEqual(self.child.waited,0)
                self.assertEqual(self.wake.waited,1)
                self.assertFalse((root/'runner-completion.json').exists())
                self.assertFalse((root/'launchd-execution-complete.json').exists())
                self.root=previous

    def test_hold_entry_and_exit_record_failures_do_not_release_anchor_early(self):
        child=FakeProcess(555)
        with patch.object(job.os,'getsid',return_value=555):
            owned=job.OwnedRunner(child)
        clock=[0.]
        def tick():
            clock[0]+=.5
            return clock[0]
        def groups():
            if clock[0]<16:
                raise OSError('Synthetic inspection failure')
            return set()
        def record_failure(*args):
            if args[1]=='runner-cleanup-unverified.json':
                self.assertEqual(child.waited,0)
                self.assertFalse(owned.closed)
            else:
                self.assertEqual(child.waited,1)
                self.assertTrue(owned.closed)
            raise OSError(28,'Synthetic full disk')
        with patch.object(job,'wall',side_effect=tick),patch.object(job.time,'sleep'), \
             patch.object(owned,'groups',side_effect=groups), \
             patch.object(owned,'exited',return_value=True), \
             patch.object(job.os,'kill') as kill,patch.object(job.os,'killpg') as group, \
             patch.object(job,'save',side_effect=record_failure) as records:
            job.hold_unverified(owned,self.root)
        self.assertTrue(owned.closed)
        self.assertEqual(child.waited,1)
        group.assert_not_called()
        self.assertGreaterEqual(kill.call_count,3)
        self.assertEqual(records.call_count,2)

    def test_unexpected_cleanup_error_also_retains_hold(self):
        owned=Mock(closed=False)
        owned.child.pid=555
        def recover():
            if owned.close.call_count==1:
                raise OSError('Synthetic signal failure')
            owned.closed=True
        owned.close.side_effect=recover
        with patch.object(job,'save',side_effect=OSError(28,'Synthetic full disk')), \
             patch.object(job.time,'sleep'):
            job.hold_unverified(owned,self.root)
        self.assertTrue(owned.closed)
        self.assertEqual(owned.close.call_count,2)

    def test_foreign_group_never_receives_a_signal(self):
        child=FakeProcess(11)
        with patch.object(job.os,'getsid',side_effect=lambda p:{11:11,22:11,33:50}[p]), \
             patch.object(job.os,'getpgrp',return_value=99), \
             patch.object(job.subprocess,'run',return_value=subprocess.CompletedProcess([],0,'22 22 S\n33 22 S\n','')):
            owned=job.OwnedRunner(child)
            with self.assertRaises(RuntimeError):
                owned.groups()

    def test_whole_upstream_timeout_interrupt_and_helper_reap(self):
        for interrupted in (False,True):
            self.clock[0]=0
            worker=FakeProcess(88)
            control=job.Control(90720,start=0)
            def pending():
                if interrupted:
                    control.stopped.set()
                else:
                    self.clock[0]=91
                return None
            worker.poll=Mock(side_effect=pending)
            with patch.object(job,'wall',side_effect=lambda:self.clock[0]), \
                 patch.object(job.subprocess,'Popen',return_value=worker), \
                 patch.object(job.time,'sleep'):
                with self.assertRaises(RuntimeError):
                    job.checked_upstream(self.p,self.root,self.root/'protocol.json','synthetic',control,self.wake)
            self.assertEqual(worker.terminated,1)
            self.assertEqual(worker.waited,1)

    def test_exact_owned_summary_companion_is_required(self):
        path=Path(self.p['build'])/'scratch/cell-current'/self.p['label']/'summary.json'
        with self.assertRaises(RuntimeError):
            job.regular(path,1024)
        self.assertEqual(json.loads(job.regular(path,1024,owned_summary=True))['outcome'],'pass')
        os.link(path,path.parent/'third-link')
        with self.assertRaises(RuntimeError):
            job.regular(path,1024,owned_summary=True)

    def test_file_links_unknown_paths_and_exclusive_records_refuse(self):
        job.save(self.root,'record.json',dict(software_only=True))
        with self.assertRaises(FileExistsError):
            job.save(self.root,'record.json',{})
        os.symlink('record.json',self.root/'link')
        with self.assertRaises(OSError):
            job.regular(self.root/'link',1024)
        os.link(self.root/'record.json',self.root/'hardlink')
        with self.assertRaises(RuntimeError):
            job.regular(self.root/'record.json',1024)

    def test_upstream_projection_binds_all_reply_text_and_edits(self):
        issue=dict(number=5,state='open',title='software',body='same',views=1)
        replies=[dict(id=1,html_url='https://example.invalid/1',body='reply',updated_at='software')]
        first=job.upstream_decisions(issue,replies)
        issue['views']=2
        self.assertEqual(first,job.upstream_decisions(issue,replies))
        for field in ('id','html_url','body','updated_at'):
            changed=[dict(replies[0])]
            changed[0][field]='changed'
            self.assertNotEqual(first,job.upstream_decisions(issue,changed))

    def test_assertion_probe_requires_the_live_helpers_actual_idle_assertion(self):
        control=job.Control(90720,start=0)
        with patch.object(job,'wall',return_value=0):
            for text,valid in [('pid 100(caffeinate): [0x1] PreventUserIdleSystemSleep named: software',True),
                               ('pid 200(caffeinate): [0x1] PreventUserIdleSystemSleep named: software',False),
                               ('pid 100(caffeinate): [0x1] PreventSystemSleep named: software',False)]:
                response=subprocess.CompletedProcess([],0,text,'')
                with patch.object(job.subprocess,'run',return_value=response):
                    self.assertEqual(job.assertion_observed(self.wake,control),valid)
            self.wake.returncode=17
            with patch.object(job.subprocess,'run') as probe:
                with self.assertRaises(RuntimeError):
                    job.assertion_observed(self.wake,control)
                probe.assert_not_called()

    def test_stuck_helper_is_killed_and_reaped_with_bounded_waits(self):
        helper=Mock()
        helper.poll.return_value=None
        helper.wait.side_effect=[subprocess.TimeoutExpired('software helper',3),0]
        job.release_helper(helper)
        helper.terminate.assert_called_once()
        helper.kill.assert_called_once()
        self.assertEqual(helper.wait.call_count,2)

    def test_acquisition_probe_is_capped_by_local_remainder(self):
        self.clock[0]=4.5
        control=job.Control(90720,start=0)
        response=subprocess.CompletedProcess([],0,
            'pid 100(caffeinate): [0x1] PreventUserIdleSystemSleep','')
        with patch.object(job,'wall',side_effect=lambda:self.clock[0]), \
             patch.object(job.subprocess,'run',return_value=response) as probe:
            self.assertTrue(job.assertion_observed(self.wake,control,deadline=5))
            self.assertEqual(probe.call_args.kwargs['timeout'],.5)
            self.clock[0]=5
            with self.assertRaises(RuntimeError):
                job.assertion_observed(self.wake,control,deadline=5)
            self.assertEqual(probe.call_count,1)

    def test_late_successful_acquisition_probe_is_rejected(self):
        control=job.Control(90720,start=0)
        probes=[]
        def response(*args,**kwargs):
            probes.append(kwargs['timeout'])
            self.clock[0]+=2
            text='' if len(probes)<3 else 'pid 100(caffeinate): [0x1] PreventUserIdleSystemSleep'
            return subprocess.CompletedProcess([],0,text,'')
        with patch.object(job,'wall',side_effect=lambda:self.clock[0]), \
             patch.object(job.subprocess,'run',side_effect=response), \
             patch.object(job.time,'sleep',side_effect=lambda t:self.clock.__setitem__(0,self.clock[0]+t)):
            with self.assertRaises(RuntimeError):
                job.acquire_assertion(self.wake,control,5)
        self.assertEqual(len(probes),3)
        self.assertAlmostEqual(probes[-1],.8)
        self.assertGreater(self.clock[0],5)

    def test_only_the_fixed_uneven_grid_run_is_admitted(self):
        p=dict(label=job.RUN_LABEL,executable_sha256='e',
            required_free_bytes=job.REQUIRED_FREE_BYTES)
        contract=dict(format=job.CONTRACT_FORMAT,held_out_set=job.HELD_OUT_SET,
            attempt_label=p['label'],build=dict(executable_sha256='e'),required_free_bytes=job.REQUIRED_FREE_BYTES)
        job.admitted(p,contract)
        for label in job.CONSUMED_LABELS:
            with self.assertRaises(RuntimeError):
                job.admitted(dict(p,label=label),dict(contract,attempt_label=label))
        with self.assertRaises(RuntimeError):
            other='acceptance-20261109-r2-refined-drawn-2'
            job.admitted(dict(p,label=other),dict(contract,attempt_label=other))
        for change in (dict(format='powerscope-native-uneven-grid-acceptance-contract-v1'),
                       dict(format='powerscope-native-uneven-lower-cells-acceptance-contract-v1'),
                       dict(held_out_set='uneven_cell_centres'),
                       dict(held_out_set='uneven_lower_cell_centres'),
                       dict(format='powerscope-native-full54-infrastructure-recovery-contract-v1'),
                       dict(format='powerscope-native-full54-acceptance-contract-v1'),
                       dict(format='powerscope-native-full54-outer-twelfths-acceptance-contract-v1'),
                       dict(format='powerscope-native-full54-outer-twelfths-infrastructure-recovery-contract-v1'),
                       dict(held_out_set=None),dict(held_out_set='outer_twelfths_cell_centers'),dict(attempt_label='acceptance-other'),
                       dict(build=dict(executable_sha256='other')),
                       dict(required_free_bytes=job.REQUIRED_FREE_BYTES+1)):
            with self.assertRaises(RuntimeError):
                job.admitted(p,dict(contract,**change))

    def test_arguments_have_no_authority_override_subset_or_resume(self):
        self.assertEqual(set(job.arguments(self.p)[2::2]),{'--bundle','--input-root','--candidate','--predictions','--calibration-archive'})

    def test_transient_metadata_timeouts_recover_only_after_positive_assertion(self):
        control=job.Control(90720,start=0)
        calls=[]
        def query(*args,**kwargs):
            calls.append(kwargs['timeout'])
            if len(calls)<3:
                self.clock[0]+=kwargs['timeout']
                raise subprocess.TimeoutExpired('synthetic pmset',kwargs['timeout'])
            self.clock[0]+=.1
            return subprocess.CompletedProcess([],0,'pid 100(caffeinate): [0x1] PreventUserIdleSystemSleep','')
        with patch.object(job,'wall',side_effect=lambda:self.clock[0]),patch.object(job.subprocess,'run',side_effect=query):
            self.assertTrue(job.assertion_observed(self.wake,control))
        self.assertEqual(calls,[5,5,5])
        self.assertLess(self.clock[0],15)

    def test_repeated_metadata_timeouts_stop_at_the_bounded_attempt_limit(self):
        control=job.Control(90720,start=0)
        def timeout(*args,**kwargs):
            self.clock[0]+=kwargs['timeout']
            raise subprocess.TimeoutExpired('synthetic pmset',kwargs['timeout'])
        with patch.object(job,'wall',side_effect=lambda:self.clock[0]),patch.object(job.subprocess,'run',side_effect=timeout) as probe:
            with self.assertRaises(RuntimeError):job.assertion_observed(self.wake,control)
        self.assertEqual(probe.call_count,3)
        self.assertEqual(self.clock[0],15)

    def test_timeout_does_not_extend_initial_or_outer_deadlines(self):
        for end in (2,5):
            self.clock[0]=0
            control=job.Control(2 if end==2 else 90720,start=0)
            def timeout(*args,**kwargs):
                self.clock[0]+=kwargs['timeout']
                raise subprocess.TimeoutExpired('synthetic pmset',kwargs['timeout'])
            with patch.object(job,'wall',side_effect=lambda:self.clock[0]),patch.object(job.subprocess,'run',side_effect=timeout) as probe:
                with self.assertRaises(RuntimeError):job.assertion_observed(self.wake,control,deadline=5)
            self.assertEqual(probe.call_count,1)
            self.assertEqual(self.clock[0],end)

    def test_helper_exit_or_cancellation_after_timeout_prevents_another_query(self):
        for cancelled in (False,True):
            self.clock[0]=0;self.wake.returncode=None
            control=job.Control(90720,start=0)
            def timeout(*args,**kwargs):
                if cancelled:control.stopped.set()
                else:self.wake.returncode=17
                raise subprocess.TimeoutExpired('synthetic pmset',kwargs['timeout'])
            with patch.object(job,'wall',side_effect=lambda:self.clock[0]),patch.object(job.subprocess,'run',side_effect=timeout) as probe:
                with self.assertRaises(RuntimeError):job.assertion_observed(self.wake,control)
            self.assertEqual(probe.call_count,1)

    def test_recovered_query_still_refuses_missing_or_late_assertion(self):
        for late in (False,True):
            self.clock[0]=0
            control=job.Control(90720,start=0)
            calls=[]
            def query(*args,**kwargs):
                calls.append(kwargs['timeout'])
                if len(calls)==1:raise subprocess.TimeoutExpired('synthetic pmset',kwargs['timeout'])
                if late:self.clock[0]=15
                return subprocess.CompletedProcess([],0,'pid 200(caffeinate): [0x1] PreventUserIdleSystemSleep','')
            with patch.object(job,'wall',side_effect=lambda:self.clock[0]),patch.object(job.subprocess,'run',side_effect=query):
                if late:
                    with self.assertRaises(RuntimeError):job.assertion_observed(self.wake,control)
                else:self.assertFalse(job.assertion_observed(self.wake,control))
            self.assertEqual(len(calls),2)


if __name__=='__main__':
    unittest.main()
