"""Arrange sweep outputs into the directory layout saved_replay.rs reads (symlinks only)."""
from pathlib import Path
import hashlib,json,os
out=Path(__file__).resolve().parent
rows=json.loads((out/'execution.json').read_text())
for r in rows:
    q=r['name'].split('/')[0];d=out/r['name']
    if r['exit_code']!=0 or r['resource_failure'] or not (d/'trace.raw').exists():continue
    inv=out/'replay'/q/'invocations/calibration'/Path(r['name']).parts[1];inv.mkdir(parents=True,exist_ok=True)
    lvl=r['level']
    (inv/f'level-{lvl}.json').write_text(json.dumps({'deck_sha256':r['deck_sha256']}))
    for s,t in [('stdout.txt',f'level-{lvl}.stdout.txt'),('stderr.txt',f'level-{lvl}.stderr.txt')]:
        (inv/t).unlink(missing_ok=True);os.symlink(d/s,inv/t)
    nat=out/'replay'/q/'native'/('call-'+r['deck_sha256'][:16]);nat.mkdir(parents=True,exist_ok=True)
    for s in ['deck.cir','trace.raw']:
        (nat/s).unlink(missing_ok=True);os.symlink(d/s,nat/s)
print('arranged',sum(1 for r in rows if r['exit_code']==0),'of',len(rows))
