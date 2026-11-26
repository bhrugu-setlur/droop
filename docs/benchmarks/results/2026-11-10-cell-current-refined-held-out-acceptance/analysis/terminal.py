"""Writes the run's terminal observation once; refuses to replace it."""
import collections, glob, hashlib, json, os, shutil, sys
R, P, A, N = sys.argv[1:5]
sha = lambda b: hashlib.sha256(b).hexdigest()
s = json.load(open(f'{A}/summary.json'))
walls = []; ids = collections.Counter(); allow = 0; raw_bytes = 0
for p in glob.glob(f'{A}/invocations/*/*/level-*.json'):
    d = json.load(open(p))
    walls.append(d['native_process_wall_elapsed_ns'] / 1e9)
    c = d['per_call_code_identity']
    ids[(c['implementation_commit'], c['measured_clean_head_before'], c['measured_clean_head_after'])] += 1
    allow += len(c['reviewed_non_build_untracked_allowlist'])
for p in glob.glob(f'{N}/call-*/trace.raw'):
    raw_bytes += os.path.getsize(p)
bad = sum(1 for rel, h in s['artifact_sha256'].items() if sha(open(f'{A}/{rel}', 'rb').read()) != h)
free = shutil.disk_usage(P).free
rc = open(f'{P}/runner-completion.json', 'rb').read()
ob = dict(format='droop-held-out-terminal-observation-v1', label=s['attempt'], contract_sha256=s['governing']['contract_sha256'],
  launched_utc=open(f'{P}/launch-time-utc.txt').read().strip(), runner_completion=json.loads(rc), runner_completion_sha256=sha(rc),
  runner_stdout=open(f'{P}/runner-stdout.txt').read(), runner_stderr_bytes=os.path.getsize(f'{P}/runner-stderr.txt'),
  summary_sha256=sha(open(f'{A}/summary.json', 'rb').read()), automatic_outcome=s['outcome'], main_conditions=s['main_conditions'],
  main_graded_pass=sum(c['outcome'] == 'pass' for c in s['cases']), main_graded_fail=s['mismatches'], main_invalid=s['invalid_conditions'],
  fill_adjacent=s['fill_adjacent'],
  fail_conditions=[[c['case_id']['event'], c['case_id']['slew_index'], c['case_id']['load_index']] for c in s['cases'] if c['outcome'] == 'fail'],
  invalid_conditions=[[c['case_id']['event'], c['case_id']['slew_index'], c['case_id']['load_index']] for c in s['cases'] if c['outcome'] == 'invalid'],
  retries=s['retries'], retry_rungs_run=sorted({r['rung'] for r in s['retry_invocations']}), returned_requests=s['returned_requests'],
  retry_requests_returned=len(s['retry_invocations']), spawned_native_children=s['spawned_native_children'], recorded_request_failures=s['recorded_request_failures'],
  terminal_failure=s['terminal_failure'], accepted_library_updated=s['accepted_library_updated'],
  artifact_hashes_rechecked=dict(files=len(s['artifact_sha256']), mismatched=bad),
  per_call_code_identity={'records': len(walls), 'distinct': [list(k) + [v] for k, v in ids.items()], 'allowlist_entries': allow},
  longest_native_call_s=round(max(walls), 1), native_output_gib=round(raw_bytes / 2**30, 1), free_space_after_gib=round(free / 2**30, 1),
  launchd_job='exited with code 0 at 05:26:20 UTC November 10 (launchctl print: not running); not yet booted out',
  model_errors_of_invalid_points='not computed', label_status='consumed by its start; no rerun, regrade or promotion performed; the authority store was not read for this record')
fd = os.open(f'{P}/terminal-observation.json', os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o644)
os.write(fd, (json.dumps(ob, indent=2) + '\n').encode()); os.close(fd)
print({k: ob[k] for k in ('main_graded_pass', 'main_graded_fail', 'main_invalid', 'fail_conditions', 'invalid_conditions', 'artifact_hashes_rechecked', 'per_call_code_identity', 'longest_native_call_s', 'native_output_gib', 'free_space_after_gib', 'summary_sha256')})
