from pathlib import Path
import json,hashlib,re,shutil,itertools
base=Path(__file__).resolve().parent;prior=base.parent/'two-condition-compact';out=base.parent/'two-condition-confirmation';out.mkdir();ident=json.loads((prior/'identities.json').read_text());rows=json.loads((prior/'matrix.json').read_text());new=[];sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
for event,h,q in itertools.product([52,55],[62.5,31.25],[3.125e-23,1.5625e-23]):
 r=next(r for r in rows if r['event']==event and r['maximum_step_fs']==h and r['charge_tolerance_c']==2.5e-22);src=prior/r['name'];name=f'e{event}-h{h:g}-q{q:g}-v2.5e-07';d=out/name;d.mkdir();deck,n=re.subn(r'chgtol=\S+',f'chgtol={q:.17e}',(src/'deck.cir').read_text());assert n==1;(d/'deck.cir').write_text(deck)
 for source in ident['source_files']:
  dest=d/'sources'/source;dest.parent.mkdir(parents=True,exist_ok=True);shutil.copyfile(src/'sources'/source,dest)
 for name2 in ['home','tmp']:(d/name2).mkdir()
 new.append({**r,'name':name,'charge_tolerance_c':q,'deck_sha256':sha(d/'deck.cir'),'baseline_level':None})
(out/'matrix.json').write_text(json.dumps(new,indent=2)+'\n');(out/'identities.json').write_text(json.dumps(ident,indent=2)+'\n')
for name in ['run.py','analyze.py']:shutil.copyfile(prior/name,out/name)
shutil.copyfile(__file__,out/'prepare.py')
(out/'protocol.md').write_text('''# Fixed final charge-refinement diagnostic

Continue the same factor-of-two ladder for exactly two more charge levels:
3.125e-23 and 1.5625e-23 C, each at h62.5 and h31.25 fs, both conditions.
Eight invocations, predeclared before execution. Voltage tolerance, solver, inputs,
model, compact three-column recording and original resource bounds are unchanged.
Only CHGTOL differs from the reviewed compact diagnostic decks. The completed
baseline reproductions establish the runner/recording control; no new baseline
is needed for this unchanged harness. No official calibration or acceptance claim.

Motivation: 52's two preceding charge refinements individually pass the current
limit but do not yet show consistently shrinking changes. This fixed continuation
checks stability, not a search over arbitrary settings for a passing pair. Compare
consecutive charge levels and both timesteps with the unchanged production current
comparator, including jumps and unaligned charge. Do not infer full calibration
from component results. If stability remains unclear, retain that limitation;
no automatic further parameter search or estimator relaxation.
''')
print('Prepared',len(new),'final prespecified charge-refinement invocations.')
