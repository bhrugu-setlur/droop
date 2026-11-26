"""One fixed uneven-grid held-out attempt. No native relaunch, resume or promotion."""
import datetime
import hashlib
import json
import os
from pathlib import Path
import re
import signal
import stat
import subprocess
import sys
import time
import urllib.request
import threading

ASSERTION_QUERY_TIMEOUT_S = 5
ASSERTION_VERIFICATION_TIMEOUT_S = 15
ASSERTION_QUERY_ATTEMPTS = 3
PROTOCOL_FORMAT = 'powerscope-one-shot-uneven-grid-acceptance-supervisor-v1'
CONTRACT_FORMAT = 'powerscope-native-refined-drawn-acceptance-contract-v1'
HELD_OUT_SET = 'refined_drawn'
RUN_LABEL = 'acceptance-20261109-r2-refined-drawn-1'
REQUIRED_FREE_BYTES = 117009077866
# Earlier held-out attempts. Their labels and prefixes are never reused.
CONSUMED_LABELS = ('acceptance-20261020-r2-full54-1', 'acceptance-20261021-r2-full54-recovery-1',
                   'acceptance-20261022-r2-full54-outer-twelfths-1',
                   'acceptance-20261023-r2-full54-outer-twelfths-recovery-1',
                   'acceptance-20261028-r2-uneven-1',
                   'acceptance-20261030-r2-uneven-lower-1')


def now():
    return datetime.datetime.now(datetime.timezone.utc).isoformat()


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


def signature(st):
    return (st.st_dev, st.st_ino, st.st_mode, st.st_nlink, st.st_uid,
            st.st_size, st.st_mtime_ns, st.st_ctime_ns)


def regular(path, cap, owned_summary=False):
    """Open every absolute ancestor without following links."""
    path = Path(path)
    require(path.is_absolute() and all(p not in ('.', '..') for p in path.parts), 'Unsafe absolute input')
    fd = os.open('/', os.O_RDONLY | os.O_DIRECTORY | os.O_CLOEXEC)
    try:
        for part in path.parts[1:-1]:
            child = os.open(part, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW | os.O_CLOEXEC, dir_fd=fd)
            os.close(fd)
            fd = child
        child = os.open(path.name, os.O_RDONLY | os.O_NOFOLLOW | os.O_CLOEXEC | os.O_NONBLOCK, dir_fd=fd)
        with os.fdopen(child, 'rb') as handle:
            before = os.fstat(handle.fileno())
            require(stat.S_ISREG(before.st_mode) and before.st_nlink == (2 if owned_summary else 1) and before.st_size <= cap, 'Unsafe or oversized input')
            companion=None
            if owned_summary:
                require(path.name=='summary.json' and before.st_uid==os.getuid() and stat.S_IMODE(before.st_mode)==0o600,'Invalid owned summary')
                names=os.listdir(fd)
                require(len(names)<=128,'Owned summary root exceeds cap')
                for name in names:
                    if re.fullmatch(r'\.powerscope-tmp-[1-9][0-9]*',name):
                        st=os.stat(name,dir_fd=fd,follow_symlinks=False)
                        if (st.st_dev,st.st_ino)==(before.st_dev,before.st_ino):
                            require(companion is None and signature(st)==signature(before),'Invalid summary companion')
                            companion=name
                require(companion is not None,'Owned summary companion missing')
            data = handle.read(cap + 1)
            require(len(data) <= cap and signature(before) == signature(os.fstat(handle.fileno())), 'Input changed while reading')
            if owned_summary:
                require(signature(os.stat(companion,dir_fd=fd,follow_symlinks=False))==signature(before)
                    and signature(os.stat(path.name,dir_fd=fd,follow_symlinks=False))==signature(before),'Owned summary or its companion changed')
            return data
    finally:
        os.close(fd)


def sha(data):
    return hashlib.sha256(data).hexdigest()


def upstream_decisions(issue, comments):
    # Ignore transport headers and counters; preserve all decision-relevant
    # issue text/state and every reply identity, body and edit timestamp.
    value = {'issue':{k:issue[k] for k in ('number','state','title','body')},
             'comments':[{k:c[k] for k in ('id','html_url','body','updated_at')} for c in comments]}
    return sha(json.dumps(value,sort_keys=True,separators=(',',':')).encode())


def fresh_upstream(root, expected):
    returned=[]
    for name,suffix in [('issue',''),('comments','/comments?per_page=100')]:
        url='https://api.github.com/repos/fossi-foundation/skywater-pdk-libs-sky130_fd_sc_hd/issues/5'+suffix
        with urllib.request.urlopen(urllib.request.Request(url,headers={'User-Agent':'Droop acceptance admission','Accept':'application/vnd.github+json'}),timeout=30) as response:
            require(response.status==200 and response.geturl()==url and response.headers.get('Link') is None,'Unexpected upstream response or pagination')
            data=response.read(1024*1024+1)
            require(len(data)<=1024*1024,'Upstream response exceeds record cap')
        value=json.loads(data)
        save(root,'startup-upstream-'+name+'.json',dict(at=now(),url=url,response_sha256=sha(data),response=value))
        returned.append(value)
    require(upstream_decisions(*returned)==expected,'Upstream decision-relevant contents changed; do not launch')


def save(root, name, value):
    require('/' not in name and name not in ('.', '..'), 'Unsafe record name')
    data = json.dumps(value, sort_keys=True, indent=2).encode() + b'\n'
    require(len(data) <= 1024 * 1024, 'Operator record exceeds cap')
    fd = os.open(root, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW | os.O_CLOEXEC)
    try:
        out = os.open(name, os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW | os.O_CLOEXEC, 0o600, dir_fd=fd)
        with os.fdopen(out, 'wb') as handle:
            handle.write(data)
            handle.flush()
            os.fsync(handle.fileno())
        os.fsync(fd)
    finally:
        os.close(fd)


def wall():
    return time.clock_gettime(time.CLOCK_MONOTONIC_RAW)


class Control:
    def __init__(self, seconds, start=None):
        self.start = wall() if start is None else start
        self.end = self.start + seconds
        self.stopped = threading.Event()

    def remaining(self):
        current = wall()
        require(current >= self.start, 'Supervisor clock moved backwards')
        return self.end - current

    def check(self, wake=None):
        require(not self.stopped.is_set(), 'Supervisor interrupted')
        require(self.remaining() > 0, 'Supervisor outer deadline expired')
        if wake is not None:
            require(wake.poll() is None, 'Required sleep assertion helper stopped')


class CleanupUnverified(RuntimeError):
    pass


class OwnedRunner:
    """Keep the leader unreaped until all inspected session groups close."""
    def __init__(self, child):
        self.child = child
        self.closed = False
        self.inspection_failures = []
        require(os.getsid(child.pid) == child.pid, 'Runner does not own its session')

    def exited(self):
        return os.waitid(os.P_PID, self.child.pid, os.WEXITED | os.WNOHANG | os.WNOWAIT) is not None

    def groups(self):
        require(not self.closed, 'Cannot signal a released session')
        ps = subprocess.run(['/bin/ps','-axo','pid=,pgid=,stat='],capture_output=True,text=True,timeout=2)
        require(ps.returncode == 0 and not ps.stderr.strip() and len(ps.stdout) <= 1024*1024, 'Cannot inspect owned session')
        rows=[]
        for line in ps.stdout.splitlines():
            pid,pgid,state=line.split()
            pid,pgid=int(pid),int(pgid)
            try:
                sid=os.getsid(pid)
            except ProcessLookupError:
                continue
            rows.append((pid,pgid,state,sid))
        groups={pgid for _,pgid,state,sid in rows if sid==self.child.pid and not state.startswith('Z')}
        for group in groups:
            require(group>1 and group!=os.getpgrp() and all(sid==self.child.pid for _,pgid,_,sid in rows if pgid==group),'Foreign process in owned group')
        return groups

    def signal_exact(self, value):
        # poll()/wait() could reap the leader and release the PID/session
        # anchor. Only close(), after verified descendant closure, may reap it.
        require(not self.closed, 'Cannot signal a released runner')
        try:
            os.kill(self.child.pid,value)
        except ProcessLookupError:
            pass

    def signal_groups(self, groups, value):
        for group in sorted(groups,key=lambda g:g==self.child.pid):
            try:
                os.killpg(group,value)
            except ProcessLookupError:
                pass

    def close(self):
        if self.closed:
            return self.child.returncode
        for grace,value in [(10,signal.SIGTERM),(5,signal.SIGKILL)]:
            # Even broken process inspection must not prevent shutdown of
            # this exact retained leader. Never signal unverified groups.
            self.signal_exact(value)
            end=wall()+grace
            while wall()<end:
                try:
                    groups=self.groups()
                except Exception as error:
                    if len(self.inspection_failures)<8:
                        self.inspection_failures.append(type(error).__name__)
                else:
                    if not groups and self.exited():
                        code=self.child.wait(timeout=5)
                        self.closed=True
                        return code
                    self.signal_groups(groups,value)
                time.sleep(.1)
        raise CleanupUnverified('Known runner stopped or killed; descendant closure remains unverified')


def release_helper(helper):
    if helper is None:
        return
    try:
        if helper.poll() is None:
            helper.terminate()
        helper.wait(timeout=3)
    except subprocess.TimeoutExpired:
        helper.kill()
        helper.wait(timeout=3)


def assertion_observed(wake,control,deadline=None):
    # Retry only a timed-out metadata query, within one fixed verification
    # window. A lost helper or a negative assertion result is never waived.
    end=min(control.end,wall()+ASSERTION_VERIFICATION_TIMEOUT_S)
    if deadline is not None:
        end=min(end,deadline)
    for _ in range(ASSERTION_QUERY_ATTEMPTS):
        control.check(wake)
        remaining=min(control.remaining(),end-wall())
        require(remaining>0,'Required sleep assertion verification deadline expired')
        try:
            check=subprocess.run(['/usr/bin/pmset','-g','assertions'],capture_output=True,text=True,
                                 timeout=min(ASSERTION_QUERY_TIMEOUT_S,remaining))
        except subprocess.TimeoutExpired:
            control.check(wake)
            continue
        control.check(wake)
        require(wall()<end,'Required sleep assertion verification deadline expired')
        require(check.returncode==0 and not check.stderr.strip() and len(check.stdout)<=1024*1024,'Cannot verify required sleep assertion')
        return re.search(r'pid\s+'+str(wake.pid)+r'\(caffeinate\):[^\n]*PreventUserIdleSystemSleep',check.stdout) is not None
    raise RuntimeError('Required sleep assertion query timed out after bounded verification attempts')


def acquire_assertion(wake,control,seconds):
    end=min(control.end,wall()+seconds)
    while True:
        require(wall()<end,'Required sleep assertion was not established')
        observed=assertion_observed(wake,control,deadline=end)
        require(wall()<end,'Required sleep assertion was not established')
        if observed:
            return
        time.sleep(min(.1,end-wall()))


def checked_upstream(p,root,protocol_path,protocol_sha,control,wake):
    """The whole HTTPS operation lives in a killable, known direct worker."""
    end=min(control.end,wall()+p['upstream_total_timeout_s'])
    env={'PATH':'/usr/bin:/bin:/usr/sbin:/sbin','LC_ALL':'C',
         'DROOP_UPSTREAM_PARENT_PID':str(os.getpid())}
    worker=None
    try:
        control.check(wake)
        worker=subprocess.Popen([str(Path(sys.executable).resolve()),'-I','-B',
            str(Path(__file__).absolute()),str(protocol_path),protocol_sha,'upstream'],
            env=env,stdin=subprocess.DEVNULL,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL,close_fds=True)
        while True:
            control.check(wake)
            require(wall()<end,'Whole upstream operation deadline expired')
            code=worker.poll()
            if code is not None:
                require(code==0,'Fresh upstream verification failed')
                break
            time.sleep(.1)
        control.check(wake)
    finally:
        # The helper's fixed upstream-only branch cannot create descendants.
        # Cancellation never waits on an unbounded socket/body read.
        release_helper(worker)


class Capture:
    """Only this bounded reader can write its retained runner stream."""
    CAP=1024*1024

    def __init__(self,pipe,root,name):
        self.pipe=pipe
        self.path=Path(root)/name
        self.observed=0
        self.retained=0
        self.digest=hashlib.sha256()
        self.prefix=hashlib.sha256()
        self.error=None
        self.eof=False
        self.failed=threading.Event()
        fd=os.open(root,os.O_RDONLY|os.O_DIRECTORY|os.O_NOFOLLOW|os.O_CLOEXEC)
        try:
            out=os.open(name,os.O_WRONLY|os.O_CREAT|os.O_EXCL|os.O_NOFOLLOW|os.O_CLOEXEC,0o600,dir_fd=fd)
        finally:
            os.close(fd)
        self.out=os.fdopen(out,'wb')
        self.thread=threading.Thread(target=self.drain,daemon=True)
        try:
            self.thread.start()
        except BaseException:
            self.out.close()
            raise

    def drain(self):
        try:
            while True:
                data=self.pipe.read(65536)
                if not data:
                    self.eof=True
                    break
                self.observed+=len(data)
                self.digest.update(data)
                # Preserve one actual offending byte, explicitly report
                # truncation/overflow, cancel, and never call the file compliant.
                kept=data[:max(0,self.CAP+1-self.retained)]
                self.out.write(kept)
                self.prefix.update(kept)
                self.retained+=len(kept)
                if self.observed>self.CAP:
                    self.failed.set()
        except BaseException as error:
            self.error=type(error).__name__
            self.failed.set()
        finally:
            try:
                self.out.flush()
                os.fsync(self.out.fileno())
            except BaseException as error:
                self.error=type(error).__name__
                self.failed.set()
            finally:
                self.out.close()
                self.pipe.close()

    def finish(self):
        self.thread.join(timeout=5)
        require(not self.thread.is_alive() and self.eof and self.error is None,'Runner stream closure unverified')
        data=regular(self.path,self.CAP+1)
        require(len(data)==self.retained and sha(data)==self.prefix.hexdigest(),'Retained runner stream changed')
        require(not self.failed.is_set() and self.observed<=self.CAP and len(data)<=self.CAP,'Runner stream exceeded its byte cap')

    def record(self):
        return dict(path=self.path.name,observed_bytes=self.observed,retained_bytes=self.retained,
            byte_cap=self.CAP,overflow=self.observed>self.CAP,truncated=self.observed>self.retained,
            observed_sha256=self.digest.hexdigest(),retained_sha256=self.prefix.hexdigest(),
            eof=self.eof,error=self.error)


def save_best_effort(root,name,value):
    # Containment must not depend on space or permissions for a fault report.
    try:
        save(root,name,value)
    except BaseException:
        pass


def hold_unverified(owned,root):
    # Scientific work is stopped/invalid. Preserve the unreaped leader/session
    # anchor until cleanup can actually be verified; never restart the runner.
    save_best_effort(root,'runner-cleanup-unverified.json',dict(at=now(),runner_pid=owned.child.pid,
        scientific_work_stopped=True,terminal_closure_verified=False,automatic_retry=False))
    while not owned.closed:
        try:
            owned.close()
        except BaseException:
            time.sleep(5)
    save_best_effort(root,'runner-cleanup-verified-late.json',dict(at=now(),owned_child_reaped=True,automatic_retry=False))


def execute(p,root,protocol_path,protocol_sha,control):
    child=owned=wake=None
    captures=[]
    code=None
    failure=None
    next_assertion=0
    summary=None
    try:
        try:
            control.check()
            wake=subprocess.Popen(['/usr/bin/caffeinate','-i','-s','-w',str(os.getpid())],
                stdin=subprocess.DEVNULL,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
            acquire_assertion(wake,control,p['assertion_start_timeout_s'])
            checked_upstream(p,root,protocol_path,protocol_sha,control,wake)
            control.check(wake)
            require(assertion_observed(wake,control),'Required sleep assertion was lost before runner launch')
            child=subprocess.Popen(arguments(p),cwd=p['build'],
                env={'HOME':str(Path.home()),'PATH':'/usr/bin:/bin:/usr/sbin:/sbin','LC_ALL':'C','LANG':'C'},
                stdin=subprocess.DEVNULL,stdout=subprocess.PIPE,stderr=subprocess.PIPE,
                close_fds=True,start_new_session=True)
            owned=OwnedRunner(child)
            captures.append(Capture(child.stdout,root,'runner-stdout.txt'))
            captures.append(Capture(child.stderr,root,'runner-stderr.txt'))
            save(root,'runner-start.json',dict(at=now(),pid=child.pid,idle_sleep_assertion_pid=wake.pid,automatic_retry=False))
            while True:
                # Also executes for an immediately exited runner.
                control.check(wake)
                if wall()>=next_assertion:
                    require(assertion_observed(wake,control),'Required sleep assertion was lost')
                    next_assertion=wall()+p['assertion_recheck_s']
                require(not any(c.failed.is_set() for c in captures),'Runner stream capture failed or exceeded its byte cap')
                if owned.exited():
                    break
                time.sleep(.25)
            code=owned.close()
            for capture in captures:
                capture.finish()
            control.check(wake)
            require(assertion_observed(wake,control),'Required sleep assertion was lost before completion')
            summary=json.loads(regular(Path(p['build'])/'scratch/cell-current'/p['label']/'summary.json',8*1024*1024,owned_summary=True))
            control.check(wake)
            require(summary['attempt']==p['label'] and summary['outcome'] in ('pass','fail','invalid')
                and code=={'pass':0,'fail':1,'invalid':2}[summary['outcome']],'Terminal result missing or inconsistent')
        except BaseException as error:
            failure=dict(error_type=type(error).__name__,message=str(error))
        finally:
            try:
                if owned is not None and not owned.closed:
                    try:
                        code=owned.close()
                    except BaseException as error:
                        failure=failure or dict(error_type=type(error).__name__,message=str(error))
                elif child is not None and owned is None:
                    # No verified session: stop only the exact direct child and
                    # refuse descendant/terminal closure.
                    try:
                        child.terminate()
                        child.wait(timeout=3)
                    except subprocess.TimeoutExpired:
                        child.kill()
                        child.wait(timeout=3)
                    failure=failure or dict(error_type='UnverifiedSession',message='Runner session ownership was not established')
            finally:
                try:
                    release_helper(wake)
                except BaseException as error:
                    failure=failure or dict(error_type=type(error).__name__,message='Sleep helper cleanup failed')
                finally:
                    for capture in captures:
                        if owned is not None and owned.closed:
                            try:
                                capture.finish()
                            except BaseException as error:
                                failure=failure or dict(error_type=type(error).__name__,message=str(error))
                    save(root,'runner-streams.json',dict(closure_verified=child is None or (owned is not None and owned.closed),streams=[c.record() for c in captures]))
            if child is None or (owned is not None and owned.closed):
                save(root,'runner-completion.json',dict(at=now(),exit_code=code,owned_child_reaped=owned is not None,
                    failure=failure,independent_evidence_review_pending=True,promotion_performed=False,automatic_retry=False))
        if failure is not None:
            save(root,'launchd-execution-error.json',dict(at=now(),failure=failure,evidence_preserved=True,
                owned_descendant_closure_verified=child is None or (owned is not None and owned.closed),automatic_retry=False))
            raise RuntimeError('Acceptance execution failed; preserve all evidence and do not retry')
        control.check()
        require(owned is not None and owned.closed and summary is not None,'Runner closure incomplete')
        save(root,'launchd-execution-complete.json',dict(at=now(),scientific_outcome=summary['outcome'],exit_code=code,
            independent_evidence_review_pending=True,promotion_performed=False,automatic_retry=False))
    finally:
        if owned is not None and not owned.closed:
            hold_unverified(owned,root)
            for capture in captures:
                try:
                    capture.finish()
                except BaseException:
                    pass  # Failed scientific work remains failed after cleanup.
            save_best_effort(root,'runner-streams-closed-late.json',dict(closure_verified=True,
                streams=[c.record() for c in captures]))


def load(protocol_path, expected):
    data = regular(protocol_path, 64 * 1024)
    require(sha(data) == expected, 'Operator protocol changed')
    p = json.loads(data)
    require(set(p) == {'format', 'label', 'service', 'build', 'executable', 'executable_sha256', 'bundle', 'input_root', 'candidate', 'predictions', 'calibration_archive', 'supervisor_sha256', 'python_sha256', 'timeout_s', 'required_free_bytes','upstream_decisions_sha256','upstream_total_timeout_s','assertion_start_timeout_s','assertion_recheck_s','assertion_query_timeout_s','assertion_verification_timeout_s','assertion_query_attempts'}, 'Unknown or missing operator field')
    require(p['format'] == PROTOCOL_FORMAT and p['timeout_s'] == 90720 and p['required_free_bytes'] == REQUIRED_FREE_BYTES, 'Operator limits changed')
    require((p['upstream_total_timeout_s'],p['assertion_start_timeout_s'],p['assertion_recheck_s']) == (90,5,30), 'Supervisor metadata limits changed')
    require((p['assertion_query_timeout_s'],p['assertion_verification_timeout_s'],p['assertion_query_attempts']) == (ASSERTION_QUERY_TIMEOUT_S,ASSERTION_VERIFICATION_TIMEOUT_S,ASSERTION_QUERY_ATTEMPTS), 'Sleep assertion verification limits changed')
    require(re.fullmatch(r'acceptance-[a-zA-Z0-9_-]+', p['label']) is not None and p['service'] == 'org.droop.acceptance.' + p['label'], 'Unsafe job identity')
    require(sha(regular(Path(__file__).absolute(), 64 * 1024)) == p['supervisor_sha256'], 'Supervisor changed')
    require(sha(regular(Path(sys.executable).resolve(), 64 * 1024 * 1024)) == p['python_sha256'], 'Python executable changed')
    require(sha(regular(p['executable'], 64 * 1024 * 1024)) == p['executable_sha256'], 'Runner executable changed')
    admitted(p, json.loads(regular(Path(p['bundle']) / 'contract.json', 128 * 1024)))
    return p


def admitted(p, contract):
    """Only the fixed uneven-grid contract; consumed attempts never relaunch."""
    require(contract['attempt_label'] == p['label'] and contract['build']['executable_sha256'] == p['executable_sha256'], 'Contract job/build mismatch')
    require(contract['format'] == CONTRACT_FORMAT and contract.get('held_out_set') == HELD_OUT_SET
        and contract['required_free_bytes'] == p['required_free_bytes'] and p['label'] == RUN_LABEL
        and p['label'] not in CONSUMED_LABELS, 'This operator is only for the fixed uneven-grid run')


def arguments(p):
    return [p['executable'], 'accept', '--bundle', p['bundle'], '--input-root', p['input_root'], '--candidate', p['candidate'], '--predictions', p['predictions'], '--calibration-archive', p['calibration_archive']]


def main():
    os.umask(0o077)
    control=Control(90720)
    require(len(sys.argv)==4 and sys.argv[3] in ('check','run','upstream'),'Expected protocol, hash and check/run/upstream')
    p=load(sys.argv[1],sys.argv[2])
    if sys.argv[3]=='check':
        return
    root=Path(sys.argv[1]).parent
    if sys.argv[3]=='upstream':
        require(os.environ.get('DROOP_UPSTREAM_PARENT_PID')==str(os.getppid()),'Unowned upstream worker')
        fresh_upstream(root,p['upstream_decisions_sha256'])
        return
    require(sys.platform=='darwin' and os.getppid()==1 and os.environ.get('DROOP_LAUNCHD_SERVICE_LABEL')==p['service'],'This run requires its one-shot launchd service')
    control.check()
    job=subprocess.run(['/bin/launchctl','print',f'gui/{os.getuid()}/{p["service"]}'],capture_output=True,text=True,timeout=min(10,control.remaining()))
    require(job.returncode==0 and 'state = running' in job.stdout and re.search(r'\bpid = '+str(os.getpid())+r'\b',job.stdout),'Wrong live launchd supervisor')
    save(root,'launchd-execution-start.json',dict(at=now(),supervisor_pid=os.getpid(),parent_pid=os.getppid(),protocol_sha256=sys.argv[2],automatic_retry=False))
    require(os.statvfs(p['build']).f_bavail*os.statvfs(p['build']).f_frsize>p['required_free_bytes'],'Insufficient launch storage')
    def stop(signum,frame):
        control.stopped.set()
    for sig in (signal.SIGTERM,signal.SIGINT,signal.SIGHUP):
        signal.signal(sig,stop)
    execute(p,root,Path(sys.argv[1]),sys.argv[2],control)


if __name__=='__main__':
    try:
        main()
    except BaseException as error:
        if len(sys.argv)==4 and sys.argv[3]=='run':
            root=Path(sys.argv[1]).parent
            if not (root/'launchd-execution-error.json').exists():
                save(root,'launchd-execution-error.json',dict(at=now(),error_type=type(error).__name__,message=str(error),automatic_retry=False,evidence_preserved=True))
        raise
