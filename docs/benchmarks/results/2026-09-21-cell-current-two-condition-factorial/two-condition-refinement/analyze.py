"""Read-only diagnostics: raw numeric reproducibility and independent-setting pairs."""
from pathlib import Path
import json,re,hashlib,itertools
import numpy as np
out=Path(__file__).resolve().parent
all_rows=json.loads((out/'execution.json').read_text())
rows=[r for r in all_rows if r['exit_code']==0 and r['resource_failure'] is None]
excluded=[r for r in all_rows if r not in rows]
def raw(path):
 b=path.read_bytes();cut=b.index(b'Binary:\n')+8;header=b[:cut].decode();n=int(re.search(r'No. Variables:\s*(\d+)',header)[1]);m=int(re.search(r'No. Points:\s*(\d+)',header)[1]);assert m<=1000000
 names=[s.split()[1] for s in header.split('Variables:\n')[1].split('Binary:')[0].strip().splitlines()]
 a=np.frombuffer(b[cut:],dtype='<f8');assert a.size==n*m and len(names)==n
 a=a.reshape(m,n);assert np.isfinite(a).all() and np.all(np.diff(a[:,0])>0)
 return names,a
curves=[];stats=[]; arrays={}
for row in rows:
 d=out/row['name'];err=(d/'stderr.txt').read_text();assert row['resource_failure'] is None and row['exit_code']==0,(row,err)
 assert 'Timestep too small' not in err
 names,a=raw(d/'trace.raw');assert a[0,0]==0 and a[-1,0]>=18e-9
 identical=None
 if (d/'baseline.raw').exists():
  bn,ba=raw(d/'baseline.raw');identical=bn==names and np.array_equal(a,ba);assert identical,(d,'baseline does not reproduce')
 deck=(d/'deck.cir').read_text();corners=[];changing=[]
 for terminal,body in re.findall(r'V_IN_(\w+) \w+ 0 PWL\(([^)]+)\)',deck):
  values=list(map(float,body.split()));pairs=list(zip(values[::2],values[1::2]))
  cs=[pairs[i][0] for i in range(1,len(pairs)-1) if (pairs[i-1][1]==pairs[i][1]) != (pairs[i][1]==pairs[i+1][1])]
  corners.extend(cs)
  if any(9.9e-9<c<10.1e-9 for c in cs):changing.append(terminal.lower())
 assert len(changing)==1
 v=a[:,names.index('v('+changing[0]+')')]; ix=np.flatnonzero((v[:-1]-.9)*(v[1:]-.9)<=0);ix=[i for i in ix if v[i]!=v[i+1] and 9.9e-9<a[i,0]<10.1e-9];assert len(ix)==1
 i=ix[0];origin=a[i,0]+(.9-v[i])*(a[i+1,0]-a[i,0])/(v[i+1]-v[i])
 t=a[:,0]-origin
 # Match production trace.rs::align_time_s: snap only window-boundary roundoff.
 for endpoint in [-8e-9,8e-9]:
  near=np.abs(t-endpoint)<=16*np.finfo(float).eps*np.maximum(np.abs(t),abs(endpoint));t[near]=endpoint
 y=-a[:,names.index('i(v_vpwr)')];arrays[row['name']]=(t,y)
 dest=d/'curve.json';dest.write_text(json.dumps(np.c_[t,y].tolist(),separators=(',',':')))
 cs=sorted(set(c-origin for c in corners if -8e-9<c-origin<8e-9))
 curves.append({'name':row['name'],'path':str(dest),'corners':cs})
 stats.append({**row,'samples':len(a),'origin_s':origin,'baseline_numeric_identical':identical,'stderr_empty':not err.strip()})
pairs=[];comparisons=[]
for a,b in itertools.combinations(rows,2):
 if a['event']!=b['event']:continue
 dif=[k for k in ['maximum_step_fs','charge_tolerance_c','voltage_tolerance_v'] if a[k]!=b[k]]
 # All pairs also include diagonal baseline and interaction comparisons.
 pairs.append([a['name'],b['name']])
 t,y=arrays[a['name']];u,z=arrays[b['name']];union=np.unique(np.r_[t,u]);union=union[(union>=-8e-9)&(union<=8e-9)];delta=np.abs(np.interp(union,t,y)-np.interp(union,u,z))
 center=-8.333333333333e-12 if a['event']==52 else 5.487e-12
 sel=np.abs(union-center)<=50e-15;k=np.flatnonzero(sel)[np.argmax(delta[sel])]
 comparisons.append({'pair':[a['name'],b['name']],'changed_settings':dif,'raw_full_max_a':float(delta.max()),'raw_local_max_a':float(delta[k]),'raw_local_peak_s':float(union[k])})
(out/'analysis.json').write_text(json.dumps({'mode':'diagnostic only','runs':stats,'excluded_resource_failures':excluded,'pairs':comparisons},indent=2)+'\n')
(out/'component-request.json').write_text(json.dumps({'curves':curves,'pairs':pairs})+'\n')
print('Verified',len(rows),'complete runs and',sum(x['baseline_numeric_identical'] is True for x in stats),'exact numerical baseline reproductions.')
for p in comparisons:
 if len(p['changed_settings'])==1:print(p['pair'],p['changed_settings'],'local uA',p['raw_local_max_a']*1e6)
