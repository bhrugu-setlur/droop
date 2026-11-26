"""Assemble a replay layout: attempt-32 levels 0-1 (unchanged decks) plus new level-2 runs. Symlinks only."""
from pathlib import Path
import glob,hashlib,json,os
out=Path(__file__).resolve().parent
a32=out.parents[3]/'docs/benchmarks/results/2026-09-16-cell-current-native-calibration-r2-32'
rep=out/'replay';assert not rep.exists()
sha=lambda p:hashlib.sha256(Path(p).read_bytes()).hexdigest()
def link(src,dst):
    dst.parent.mkdir(parents=True,exist_ok=True);os.symlink(src,dst)
old=0
for inv in sorted((a32/'invocations/calibration').iterdir()):
    for lvl in (0,1):
        for suffix in ('json','stdout.txt','stderr.txt'):
            link(inv/f'level-{lvl}.{suffix}',rep/'invocations/calibration'/inv.name/f'level-{lvl}.{suffix}')
        old+=1
for call in sorted((a32/'native').glob('call-*')):
    link(call,rep/'native'/call.name)
new=0
for r in json.loads((out/'execution.json').read_text()):
    d=out/r['name']
    if r['exit_code']!=0 or r['resource_failure'] or not (d/'trace.raw').exists():continue
    name=Path(r['name']).name
    inv=rep/'invocations/calibration'/name
    (inv).mkdir(parents=True,exist_ok=True)
    (inv/'level-2.json').write_text(json.dumps({'deck_sha256':r['deck_sha256']}))
    link(d/'stdout.txt',inv/'level-2.stdout.txt');link(d/'stderr.txt',inv/'level-2.stderr.txt')
    nat=rep/'native'/('prescreen-'+r['deck_sha256'][:16])
    if not nat.exists():link(d/'deck.cir',nat/'deck.cir');link(d/'trace.raw',nat/'trace.raw')  # identical decks share one trace
    new+=1
print('levels 0-1 reused',old,'level-2 new',new)
