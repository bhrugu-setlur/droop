"""Prepare an explicitly non-authoritative native diagnostic; never admit calibration."""
from pathlib import Path
import hashlib,json,re,shutil
root=Path.cwd(); out=root/'target/two-condition-factorial'
archive=root.parent.parent/'docs/benchmarks/results/2026-09-16-cell-current-native-calibration-r2-32'
sources=root.parent.parent/'.superpowers/sdd/2026-08-28-cell-current-validation/native-source-candidate'
manifest=json.loads((root/'fixtures/cell-current/input-manifest-r2-calibration.json').read_text())
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
exe=Path('/opt/homebrew/bin/ngspice');assert sha(exe)==manifest['ngspice']['executable_sha256']
for item in manifest['sources']:assert sha(sources/item['relative_path'])==item['sha256'],item['relative_path']
lookup={sha(p/'deck.cir'):p for p in (archive/'native').glob('call-*') if (p/'deck.cir').is_file()}
rows=[];archive_identities={}
for event,load in [(52,0),(55,2)]:
 recs=[json.loads((archive/f'invocations/calibration/event-{event}-calibration-slew-0-load-{load}/level-{level}.json').read_text()) for level in (1,2)]
 for r in recs:
  original=lookup[r['deck_sha256']]
  archive_identities[r['deck_sha256']]={'directory':str(original.relative_to(archive)),'trace_sha256':sha(original/'trace.raw')}
 decks=[(lookup[r['deck_sha256']]/'deck.cir').read_text() for r in recs]
 def normalized(s):
  s=re.sub(r'chgtol=[\deE.+-]+','chgtol=Q',s)
  s=re.sub(r'vntol=[\deE.+-]+','vntol=V',s)
  return re.sub(r'^\.tran \S+ (\S+) (\S+) \S+$',r'.tran H \1 \2 H',s,flags=re.M)
 assert normalized(decks[0])==normalized(decks[1])
 for h,q,v in __import__('itertools').product((125.,62.5),(5e-22,2.5e-22),(5e-7,2.5e-7)):
   name=f'e{event}-h{h:g}-q{q:g}-v{v:g}'; run=out/name;run.mkdir()
   deck=decks[0]
   # Preserve exact archived numeric spellings for both baseline reproductions.
   step=re.search(r'^\.tran (\S+)',decks[0 if h==125 else 1],re.M)[1]
   charge=re.search(r'chgtol=(\S+)',decks[0 if q==5e-22 else 1])[1]
   voltage=re.search(r'vntol=(\S+)',decks[0 if v==5e-7 else 1])[1]
   deck,n=re.subn(r'chgtol=\S+',f'chgtol={charge}',deck);assert n==1
   deck,n=re.subn(r'vntol=\S+',f'vntol={voltage}',deck);assert n==1
   deck,n=re.subn(r'^\.tran \S+ (\S+) (\S+) \S+$',lambda m:f'.tran {step} {m[1]} {m[2]} {step}',deck,flags=re.M);assert n==1
   (run/'deck.cir').write_text(deck)
   for item in manifest['sources']:
    dest=run/'sources'/item['relative_path'];dest.parent.mkdir(parents=True,exist_ok=True);shutil.copyfile(sources/item['relative_path'],dest)
   (run/'home').mkdir();(run/'tmp').mkdir()
   baseline=0 if h==125 and q==5e-22 and v==5e-7 else 1 if h==62.5 and q==2.5e-22 and v==2.5e-7 else None
   if baseline is not None:
    assert deck==decks[baseline]
    shutil.copyfile(lookup[recs[baseline]['deck_sha256']]/'trace.raw',run/'baseline.raw')
   rows.append(dict(name=name,event=event,slew=0,load=load,maximum_step_fs=h,charge_tolerance_c=q,voltage_tolerance_v=v,deck_sha256=sha(run/'deck.cir'),baseline_level=None if baseline is None else baseline+1))
(out/'matrix.json').write_text(json.dumps(rows,indent=2)+'\n')
identity={'ngspice_sha256':sha(exe),'manifest_sha256':sha(root/'fixtures/cell-current/input-manifest-r2-calibration.json'),'source_files':{x['relative_path']:x['sha256'] for x in manifest['sources']},'archive_decks':archive_identities}
(out/'identities.json').write_text(json.dumps(identity,indent=2)+'\n')
print('Prepared',len(rows),'diagnostic decks; exact executable and source hashes verified.')
