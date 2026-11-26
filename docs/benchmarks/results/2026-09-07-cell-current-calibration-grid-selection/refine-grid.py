from pathlib import Path
import json,gzip,bisect,math,hashlib
root=Path.cwd(); archive=root/'docs/benchmarks/results/2026-09-05-cell-current-native-readiness-r2-6'
summary=json.loads((archive/'summary.json').read_text())
# The native calls follow the summary's canonical invocation inventory.
keys=summary['invocation_inventory']
print(type(keys[0]),str(keys[0])[:200],flush=True)
profile=json.loads((root/'fixtures/cell-current/reference-profile-r2-calibration-provisional.json').read_text())
window=(-8e-9,8e-9); target=2.5e-7
seed={float(f'{i}e-12') for i in range(-8000,8001,8)}
seed.update(float(f'{j*25}e-14') for j in range(-400,1201))
seed.update([-8e-9,0.0,8e-9])
for slew in [1e-11,7.55e-10,1.5e-9]: seed.update([-slew/(.8-.2)/2,slew/(.8-.2)/2])
def curve(data,event):
 text=data.decode(); n=int(text.split('No. Variables: ')[1].splitlines()[0]);v=text.split('Values:\n',1)[1].split(); stride=n+1
 t=[float(v[i+1]) for i in range(0,len(v),stride)]; y=[-float(v[i+2]) for i in range(0,len(v),stride)]
 # Changed input vector is selected from the canonical before-pin order.
 inputs=event['before']; changed=next(i for i,p in enumerate(inputs) if p['pin']==event['changed']);a=[float(v[i+4+changed]) for i in range(0,len(v),stride)]
 crossings=[]
 for i in range(len(t)-1):
  if (a[i]<.9<a[i+1] and event['edge']=='rise') or (a[i]>.9>a[i+1] and event['edge']=='fall'):
   crossings.append(t[i]+(.9-a[i])/(a[i+1]-a[i])*(t[i+1]-t[i]))
 for i in range(1,len(t)-1):
  if a[i]==.9 and ((a[i-1]<.9<a[i+1] and event['edge']=='rise') or(a[i-1]>.9>a[i+1] and event['edge']=='fall')):crossings.append(t[i])
 crossings=[x for x in crossings if abs(x-1e-8)<=1e-12];assert len(set(crossings))==1,crossings
 origin=crossings[0];x=[z-origin for z in t]
 for i,z in enumerate(x):
  for b in window:
   if abs(z-b)<=16*math.ulp(1.0)*max(abs(z),abs(b)):x[i]=b
 return x,y

def interp(x,y,t):
 i=bisect.bisect_left(x,t)
 if i<len(x) and x[i]==t:return y[i]
 assert 0<i<len(x),(t,x[0],x[-1])
 return y[i-1]+(y[i]-y[i-1])*((t-x[i-1])/(x[i]-x[i-1]))
def refine(grid,curves):
 for cycle in range(30):
  knots=sorted(grid); extra=set(); maximum=0
  for x,y in curves:
   samples=[interp(x,y,t) for t in knots]
   for j,(a,b) in enumerate(zip(knots,knots[1:])):
    lo=bisect.bisect_right(x,a);hi=bisect.bisect_left(x,b); worst=0;at=None
    for k in range(lo,hi):
     value=samples[j]+(samples[j+1]-samples[j])*((x[k]-a)/(b-a));err=abs(value-y[k])
     if err>worst:worst=err;at=x[k]
    maximum=max(maximum,worst)
    if worst>target:extra.add(at)
  if not extra:return knots,maximum
  grid.update(extra)
 raise AssertionError('grid refinement did not stabilize')
manifest=json.loads((root/'fixtures/cell-current/input-manifest-r2-calibration.json').read_text());records=[]
for event in manifest['events']:
 eid=event['id'];curves=[];sources=[]
 for i,key in enumerate(keys):
  if key['event']==eid and key['kind']=='calibration':
   path=archive/f'native/call-{i:04}/trace.raw.gz';raw=gzip.decompress(path.read_bytes());curves.append(curve(raw,event));sources.append(hashlib.sha256(raw).hexdigest())
 if eid==0:
  for i in range(3):
   path=root/f'docs/benchmarks/results/2026-09-06-cell-current-native-calibration-r2-1/native/call-{i:04}/trace.raw.gz';raw=gzip.decompress(path.read_bytes());curves.append(curve(raw,event));sources.append(hashlib.sha256(raw).hexdigest())
 assert len(curves) in [3,6]
 grid,maximum=refine(set(seed),curves)
 assert len(grid)<=11096
 profile['event_grids'][eid]['time_grid_s']=grid
 records.append({'event_id':eid,'points':len(grid),'maximum_saved_trace_resampling_error_a':maximum,'raw_sha256':sources})
 if eid%10==0:print('event',eid,'points',len(grid),'error',maximum,flush=True)
encoded=(json.dumps(profile,separators=(',',':'))+'\n').encode();assert len(encoded)<=4*1024*1024,len(encoded)
p=root/'fixtures/cell-current/reference-profile-r2-calibration-grid-provisional.json'
with p.open('xb') as f:f.write(encoded)
record={'method':'Deterministic shared per-event grid: 8 ps background throughout [-8,+8] ns, 0.25 ps within [-100,+300] ps, exact measurement ramp endpoints for all three calibration slews; add largest-error raw knots until every retained event trace is within 0.25 microampere. Uses 252 readiness event traces and three first-condition calibration traces only. Fixed production resampling cap stays 1 microampere; this does not assert unmeasured conditions pass. No held-out trace used.','profile_sha256':hashlib.sha256(encoded).hexdigest(),'profile_byte_len':len(encoded),'events':records}
(root/'target/calibration-time-fix/grid-analysis.json').write_text(json.dumps(record,indent=2)+'\n')
print('PROFILE',len(encoded),record['profile_sha256'],flush=True)
