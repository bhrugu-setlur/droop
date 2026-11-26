from pathlib import Path
import json,hashlib,re,shutil
root=Path.cwd();base=Path(__file__).resolve().parent;out=base.parent/'two-condition-candidate';out.mkdir();archive=root.parent.parent/'docs/benchmarks/results/2026-09-16-cell-current-native-calibration-r2-32';ident=json.loads((base/'identities.json').read_text());sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest();lookup={sha(p/'deck.cir'):p for p in (archive/'native').glob('call-*') if (p/'deck.cir').is_file()};rows=[]
for e,l in [(52,0),(55,2)]:
 source=next((base/'e52-h125-q5e-22-v5e-07'/'sources').glob('hd')).parent
 for level,h,v in [(0,250.,1e-6),(1,125.,5e-7)]:
  record=json.loads((archive/f'invocations/calibration/event-{e}-calibration-slew-0-load-{l}/level-{level}.json').read_text());src=lookup[record['deck_sha256']];name=f'e{e}-h{h:g}-q6.25e-23-v{v:g}';d=out/name;d.mkdir()
  original=(src/'deck.cir').read_text();deck,n=re.subn(r'chgtol=\S+','chgtol=6.24999999999999942e-23',original);assert n==1;(d/'deck.cir').write_text(deck)
  ident['archive_decks'][record['deck_sha256']]={'directory':str(src.relative_to(archive)),'trace_sha256':sha(src/'trace.raw')}
  for f in ident['source_files']:
   p=d/'sources'/f;p.parent.mkdir(parents=True,exist_ok=True);shutil.copyfile(source/f,p)
  for f in ['home','tmp']:(d/f).mkdir()
  rows.append(dict(name=name,event=e,slew=0,load=l,maximum_step_fs=h,charge_tolerance_c=6.25e-23,voltage_tolerance_v=v,deck_sha256=sha(d/'deck.cir'),baseline_level=None,original_deck_sha256=record['deck_sha256']))
(out/'matrix.json').write_text(json.dumps(rows,indent=2)+'\n');(out/'identities.json').write_text(json.dumps(ident,indent=2)+'\n')
for name in ['run.py','analyze.py']:shutil.copyfile(base/name,out/name)
shutil.copyfile(__file__,out/'prepare.py')
(out/'protocol.md').write_text('''# Original-timestep candidate confirmation

Four event-only diagnostics, two conditions at their original 250 and 125 fs
levels, changing only CHGTOL to 6.25e-23 C. Together with completed h62.5 fs traces,
these check the original three-level schedule under the candidate uniform charge
tolerance. Selection uses the finest three charge levels: all 15 pairwise current
comparisons per condition pass across both tested timesteps. Confirmed refinements
at 3.125e-23 and 1.5625e-23 support the choice. No new parameter search.

Original full six-column recording, model, voltage tolerances, source waveforms,
limits and reviewed runner remain. Same two children, 120 seconds, 16 MiB raw and
1 MiB stream bounds. No controls, calibration or acceptance claim. Candidate must
pass both original adjacent comparisons and its independent reconstruction checks
before being proposed as a provisional profile; full native validation remains.
''')
print('Prepared four original-timestep candidate diagnostics.')
