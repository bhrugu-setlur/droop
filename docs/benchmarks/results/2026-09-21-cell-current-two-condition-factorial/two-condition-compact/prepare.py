from pathlib import Path
import hashlib,json,re,shutil
base=Path(__file__).resolve().parent;ref=base.parent/'two-condition-refinement';out=base.parent/'two-condition-compact';out.mkdir()
rows=json.loads((ref/'matrix.json').read_text());ident=json.loads((ref/'identities.json').read_text());sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest();new=[]
for r in rows:
 if r['maximum_step_fs']!=31.25 and r['baseline_level']!=2:continue
 src=ref/r['name'];d=out/r['name'];d.mkdir();deck=(src/'deck.cir').read_text()
 changing=[]
 for term,body in re.findall(r'V_IN_(\w+) \w+ 0 PWL\(([^)]+)\)',deck):
  nums=list(map(float,body.split()));pts=list(zip(nums[::2],nums[1::2]))
  if any(9.9e-9<a[0]<10.1e-9 and a[1]!=b[1] for a,b in zip(pts,pts[1:])):changing.append(term.lower())
 assert len(changing)==1
 deck,n=re.subn(r'^write trace.raw .*$',f'write trace.raw time i(v_vpwr) v({changing[0]})',deck,flags=re.M);assert n==1
 (d/'deck.cir').write_text(deck)
 for name in ident['source_files']:
  dest=d/'sources'/name;dest.parent.mkdir(parents=True,exist_ok=True);shutil.copyfile(src/'sources'/name,dest)
 for name in ['home','tmp']:(d/name).mkdir()
 if r['baseline_level']==2:shutil.copyfile(src/'baseline.raw',d/'baseline.raw')
 new.append({**r,'deck_sha256':sha(d/'deck.cir'),'recorded_signals':['time','i(v_vpwr)',f'v({changing[0]})']})
(out/'matrix.json').write_text(json.dumps(new,indent=2)+'\n');(out/'identities.json').write_text(json.dumps(ident,indent=2)+'\n')
for name in ['run.py','analyze.py']:shutil.copyfile(base/name,out/name)
shutil.copyfile(__file__,out/'prepare.py')
p=out/'analyze.py';s=p.read_text().replace('identical=bn==names and np.array_equal(a,ba)','identical=all(n in bn for n in names) and np.array_equal(a,ba[:,[bn.index(n) for n in names]])');p.write_text(s)
(out/'protocol.md').write_text('''# Compact-output refinement diagnostic

The full-signal 31.25 fs runs exceed the unchanged 16 MiB raw-file bound and are
excluded. Retry those six fixed settings, plus two h62.5 fs q2.5e-22 baseline
reproductions, changing ONLY the recorded vectors to time, supply current and the
single changing input voltage. Every current sample is retained; no decimation,
smoothing, altered stimulus, solver setting or error limit. Recording occurs after
simulation. Compare both baseline arrays exactly against those three columns of
the archived six-column arrays to verify recording has not changed the solution.

Same twelve pinned source files, executable identity and reviewed runner. Fixed
matrix h31.25 fs x q2.5e-22/1.25e-22/6.25e-23 for each condition, v2.5e-7 V, Gear-2,
plus baselines. Maximum two children, 120 s each, 16 MiB raw, 1 MiB per text stream;
exclusive outputs, private environment and sources, no deletion. No acceptance,
control validation or official calibration claim. Full native calibration retains
its original recording and admission requirements. The component diagnostic uses
only current, changing-input crossing alignment, exact emitted corners and the
unchanged production current-comparison functions; it cannot validate omitted
signals or other calibration checks.
''')
print('Prepared',len(new),'compact-output diagnostics.')
