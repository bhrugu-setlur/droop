"""Bounded charge-tolerance sweep on seven key conditions; no admission or official records.
Decks are attempt-36 decks with only the chgtol token rewritten (uniform across levels)."""
from pathlib import Path
import ctypes,glob,hashlib,json,os,re
out=Path(__file__).resolve().parent
parent=out.parents[3]
a36=parent/'docs/benchmarks/results/2026-09-23-cell-current-native-calibration-r2-36'
sources=parent/'.superpowers/sdd/2026-08-28-cell-current-validation/native-source-candidate'
manifest=json.loads((out.parents[1]/'fixtures/cell-current/input-manifest-r2-calibration.json').read_text())
sha=lambda p:hashlib.sha256(Path(p).read_bytes()).hexdigest()
exe=Path('/opt/homebrew/Cellar/ngspice/47/bin/ngspice');assert sha(exe)==manifest['ngspice']['executable_sha256']
for s in manifest['sources']:assert sha(sources/s['relative_path'])==s['sha256']
libc=ctypes.CDLL('/usr/lib/libSystem.B.dylib',use_errno=True);libc.clonefile.argtypes=[ctypes.c_char_p,ctypes.c_char_p,ctypes.c_int]
def clone(a,b):
    if libc.clonefile(os.fsencode(a),os.fsencode(b),0)!=0:raise OSError(ctypes.get_errno(),str(b))
CONDITIONS={(13,0,2),(35,0,1),(42,0,0),(64,0,2),(81,1,0),(52,0,0),(55,0,2)}
decks={sha(p):p for p in glob.glob(str(a36/'native/call-*/deck.cir'))}
m={}
for x in json.loads((a36/'summary.json').read_text())['invocations']:
    k=x['key']
    if (k['event'],k['slew_index'],k['load_index']) in CONDITIONS:
        m[(k['event'],k['kind'],k['slew_index'],k['load_index'],k['level'])]=decks[x['state']['deck_sha256']]
assert len(m)==7*9,len(m)
rows=[]
for q in (1.25e-22,2.5e-22,5e-22):
    for key in sorted(m):
        event,kind,slew,load,level=key
        base=Path(m[key]).read_text()
        deck,n=re.subn(r'chgtol=6\.24999999999999942e-23 ',f'chgtol={q:.17e} ',base);assert n==1
        name=f'q{q:g}/event-{event:02d}-{kind}-slew-{slew}-load-{load}/L{level}'
        d=out/name;d.mkdir(parents=True);(d/'deck.cir').write_text(deck)
        for s in manifest['sources']:
            dest=d/'sources'/s['relative_path'];dest.parent.mkdir(parents=True,exist_ok=True);clone(sources/s['relative_path'],dest)
        (d/'home').mkdir();(d/'tmp').mkdir()
        rows.append(dict(name=name,charge_tolerance_c=q,event=event,kind=kind,slew=slew,load=load,level=level,deck_sha256=sha(d/'deck.cir')))
(out/'matrix.json').write_text(json.dumps(rows,indent=2)+'\n')
(out/'identities.json').write_text(json.dumps({'ngspice_sha256':sha(exe),'source_files':{s['relative_path']:s['sha256'] for s in manifest['sources']}},indent=2)+'\n')
print(len(rows),'decks prepared')
