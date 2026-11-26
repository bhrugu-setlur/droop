"""Bounded local diagnostic only; produces no calibration admission/result records."""
from pathlib import Path
import concurrent.futures,hashlib,json,os,signal,subprocess,time
out=Path(__file__).resolve().parent
(out/'execution-started').open('x').close()
def write_json(path,value):
 with path.open('x') as f:json.dump(value,f,indent=2);f.write('\n')
rows=json.loads((out/'matrix.json').read_text()); identity=json.loads((out/'identities.json').read_text())
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
exe=Path('/opt/homebrew/Cellar/ngspice/47/bin/ngspice');assert sha(exe)==identity['ngspice_sha256']
inputs=[out/'prepare.py',out/'run.py',out/'matrix.json',out/'identities.json']
inputs += [p for r in rows for p in [out/r['name']/'deck.cir',*[out/r['name']/'sources'/name for name in identity['source_files']]]]
inputs += [out/r['name']/'baseline.raw' for r in rows if (out/r['name']/'baseline.raw').exists()]
before={str(p.relative_to(out)):sha(p) for p in inputs}
write_json(out/'execution-input-hashes.json',before)
def run(row):
 d=out/row['name']; assert sha(d/'deck.cir')==row['deck_sha256']
 for name,digest in identity['source_files'].items():assert sha(d/'sources'/name)==digest
 assert not (d/'stdout.txt').exists() and not (d/'trace.raw').exists()
 env={'PATH':'/usr/bin:/bin','HOME':str(d/'home'),'TMPDIR':str(d/'tmp'),'LC_ALL':'C','LANG':'C'}
 start=time.monotonic();failure=None
 with (d/'stdout.txt').open('xb') as stdout,(d/'stderr.txt').open('xb') as stderr:
  p=subprocess.Popen([str(exe),'-n','-D','ngbehavior=hsa','-b','deck.cir'],cwd=d,env=env,stdout=stdout,stderr=stderr,start_new_session=True)
  while p.poll() is None:
   if time.monotonic()-start>120:failure='120 second timeout'
   for name,cap in [('stdout.txt',1048576),('stderr.txt',1048576),('trace.raw',16777216)]:
    f=d/name
    if f.exists() and f.stat().st_size>cap:failure=f'{name} byte cap'
   if failure:
    try:os.killpg(p.pid,signal.SIGTERM)
    except ProcessLookupError:pass
    try:p.wait(timeout=2)
    except subprocess.TimeoutExpired:
     os.killpg(p.pid,signal.SIGKILL);p.wait(timeout=10)
    break
   time.sleep(.1)
 for name,cap in [('stdout.txt',1048576),('stderr.txt',1048576),('trace.raw',16777216)]:
  f=d/name
  if f.exists() and f.stat().st_size>cap:failure=f'{name} byte cap'
 result={**row,'exit_code':p.returncode,'seconds':round(time.monotonic()-start,3),'resource_failure':failure}
 for name in ['deck.cir','stdout.txt','stderr.txt','trace.raw']:
  if (d/name).exists():result[name+'_sha256']=sha(d/name)
 write_json(d/'execution.json',result);print(row['name'],result['exit_code'],result['seconds'],failure,flush=True)
 return result
with concurrent.futures.ThreadPoolExecutor(max_workers=4) as pool:results=list(pool.map(run,rows))
assert sha(exe)==identity['ngspice_sha256']
for name,digest in before.items():assert sha(out/name)==digest,name
write_json(out/'execution.json',results)
print('All diagnostic inputs unchanged.',flush=True)
