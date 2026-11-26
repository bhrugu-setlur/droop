from pathlib import Path
import json,hashlib,re,shutil,itertools
base=Path(__file__).resolve().parent;out=base.parent/'two-condition-refinement';out.mkdir()
rows=json.loads((base/'matrix.json').read_text());ident=json.loads((base/'identities.json').read_text());sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest();new=[]
for event in [52,55]:
 original=next(r for r in rows if r['event']==event and r['baseline_level']==2);src=base/original['name'];template=(src/'deck.cir').read_text()
 for h,q in itertools.product([62.5,31.25],[2.5e-22,1.25e-22,6.25e-23]):
  name=f'e{event}-h{h:g}-q{q:g}-v2.5e-07';d=out/name;d.mkdir()
  deck=template
  if h!=62.5:
   step=f'{h*1e-15:.17e}';deck,n=re.subn(r'^\.tran \S+ (\S+) (\S+) \S+$',lambda m:f'.tran {step} {m[1]} {m[2]} {step}',deck,flags=re.M);assert n==1
  if q!=2.5e-22:deck,n=re.subn(r'chgtol=\S+',f'chgtol={q:.17e}',deck);assert n==1
  (d/'deck.cir').write_text(deck)
  for source in ident['source_files']:
   dest=d/'sources'/source;dest.parent.mkdir(parents=True,exist_ok=True);shutil.copyfile(src/'sources'/source,dest)
  (d/'home').mkdir();(d/'tmp').mkdir();baseline=h==62.5 and q==2.5e-22
  if baseline:shutil.copyfile(src/'trace.raw',d/'baseline.raw');assert deck==template
  new.append({**original,'name':name,'maximum_step_fs':h,'charge_tolerance_c':q,'deck_sha256':sha(d/'deck.cir'),'baseline_level':2 if baseline else None})
(out/'matrix.json').write_text(json.dumps(new,indent=2)+'\n');(out/'identities.json').write_text(json.dumps(ident,indent=2)+'\n')
shutil.copyfile(base/'run.py',out/'run.py');shutil.copyfile(__file__,out/'prepare.py');shutil.copyfile(base/'analyze.py',out/'analyze.py')
(out/'protocol.md').write_text('''# Prespecified charge/timestep refinement diagnostic

Follow-up to the user-authorized factorial: two conditions, maximum steps 62.5/31.25 fs,
charge tolerances 2.5e-22/1.25e-22/6.25e-23 C, voltage tolerance fixed at 2.5e-7 V.
Twelve runs, including one exact repeated baseline per condition. This geometric
refinement ladder is fixed before execution. Compare consecutive charge levels at
fixed timestep and timestep levels at fixed charge tolerance; seek decreasing
waveform/estimator differences under unchanged 1 microamp limits. A single passing
pair is insufficient to establish convergence. Keep every raw sample.

Same reviewed diagnostic-only runner, pinned simulator and copied source identities,
resource bounds, isolated environment, exclusive outputs and frozen inputs as the
first matrix. No controls, official native calibration admission, approval records,
held-out tests or condition-validation claim. Further official calibration must
satisfy the unchanged checked route. No source/stimulus/integration-method or
Newton-tolerance changes.
''')
print('Prepared',len(new),'fixed refinement diagnostic runs.')
