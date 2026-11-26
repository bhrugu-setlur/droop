"""Bounded full-inventory prescreen for uniform CHGTOL 5e-22: re-simulate only level 2
(attempt-32 decks with chgtol 2.5e-22 -> 5e-22); levels 0 and 1 reuse attempt-32 traces,
whose decks are unchanged under this setting. No admission or official records."""
from pathlib import Path
import ctypes,glob,hashlib,json,os,re
out=Path(__file__).resolve().parent
parent=out.parents[3]
a32=parent/'docs/benchmarks/results/2026-09-16-cell-current-native-calibration-r2-32'
sources=parent/'.superpowers/sdd/2026-08-28-cell-current-validation/native-source-candidate'
manifest=json.loads((out.parents[1]/'fixtures/cell-current/input-manifest-r2-calibration.json').read_text())
sha=lambda p:hashlib.sha256(Path(p).read_bytes()).hexdigest()
exe=Path('/opt/homebrew/Cellar/ngspice/47/bin/ngspice');assert sha(exe)==manifest['ngspice']['executable_sha256']
for s in manifest['sources']:assert sha(sources/s['relative_path'])==s['sha256']
libc=ctypes.CDLL('/usr/lib/libSystem.B.dylib',use_errno=True);libc.clonefile.argtypes=[ctypes.c_char_p,ctypes.c_char_p,ctypes.c_int]
def clone(a,b):
    if libc.clonefile(os.fsencode(a),os.fsencode(b),0)!=0:raise OSError(ctypes.get_errno(),str(b))
decks={sha(p):Path(p).parent for p in glob.glob(str(a32/'native/call-*/deck.cir'))}
rows=[]
for x in json.loads((a32/'summary.json').read_text())['invocations']:
    k=x['key']
    if k['level']!=2:continue
    base=(decks[x['state']['deck_sha256']]/'deck.cir').read_text()
    deck,n=re.subn(r'chgtol=2\.49999999999999977e-22 ',f'chgtol={5e-22:.17e} ',base);assert n==1,k
    name=f"event-{k['event']:02d}-{k['kind']}-slew-{k['slew_index']}-load-{k['load_index']}"
    d=out/'runs'/name;d.mkdir(parents=True);(d/'deck.cir').write_text(deck)
    for s in manifest['sources']:
        dest=d/'sources'/s['relative_path'];dest.parent.mkdir(parents=True,exist_ok=True);clone(sources/s['relative_path'],dest)
    (d/'home').mkdir();(d/'tmp').mkdir()
    rows.append(dict(name='runs/'+name,event=k['event'],kind=k['kind'],slew=k['slew_index'],load=k['load_index'],level=2,deck_sha256=sha(d/'deck.cir')))
assert len(rows)==2268
(out/'matrix.json').write_text(json.dumps(rows,indent=2)+'\n')
(out/'identities.json').write_text(json.dumps({'ngspice_sha256':sha(exe),'source_files':{s['relative_path']:s['sha256'] for s in manifest['sources']}},indent=2)+'\n')
print(len(rows),'level-2 decks prepared')
