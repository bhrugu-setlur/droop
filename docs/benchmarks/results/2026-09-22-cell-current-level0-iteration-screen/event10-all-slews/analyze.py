"""Summarize the event-10 diagnostic: completion, full-duration coverage and numeric identity."""
from pathlib import Path
import glob,hashlib,json,collections
out=Path(__file__).resolve().parent
res=out.parents[3]/'docs/benchmarks/results'
a34=res/'2026-09-22-cell-current-native-calibration-r2-34'
raw34={hashlib.sha256(open(p,'rb').read()).hexdigest():p for p in glob.glob(str(a34/'native/call-*/trace.raw'))}
def payload(p):
    b=Path(p).read_bytes();i=b.index(b'Binary:\n')+8
    head=b[:i].decode(errors='replace')
    pts=int(next(l.split(':')[1] for l in head.splitlines() if l.startswith('No. Points')))
    return head,b[i:],pts
rows=json.loads((out/'execution.json').read_text())
by={};summary=collections.Counter();report=[]
for r in rows:
    d=out/r['name'];raw=d/'trace.raw'
    ok=r['exit_code']==0 and r['resource_failure'] is None and raw.exists()
    info=dict(name=r['name'],exit_code=r['exit_code'],seconds=r['seconds'],completed=ok)
    if ok:
        head,data,pts=payload(raw);info['points']=pts;by[r['name']]=data
        if r['attempt34_raw_sha256']:
            info['identical_to_attempt34']=payload(raw34[r['attempt34_raw_sha256']])[1]==data
    else:
        err=(d/'stderr.txt').read_text(errors='replace').strip().splitlines()
        info['error']=err[0][:160] if err else ''
    report.append(info);summary[(r['iteration_limit'],ok)]+=1
for info in report:
    itl,rest=info['name'].split('/',1)
    if itl!='itl200' and info['completed'] and ('itl200/'+rest) in by:
        info['identical_to_itl200']=by['itl200/'+rest]==by[info['name']]
(out/'analysis.json').write_text(json.dumps(report,indent=2)+'\n')
for itl in (200,400,1000):print(f'itl4={itl}: completed {summary[(itl,True)]}/81')
for info in report:
    if not info['completed']:print('FAILED',info['name'],info.get('error'))
for k in ('identical_to_attempt34','identical_to_itl200'):
    v=[i[k] for i in report if k in i];print(k,sum(v),'of',len(v))
print('slowest',max(r['seconds'] for r in rows),'s')
