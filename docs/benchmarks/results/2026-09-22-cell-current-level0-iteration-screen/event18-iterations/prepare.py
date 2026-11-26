"""Prepare bounded event-18 iteration diagnostics; creates no calibration admission or result records.

Decks come from attempt 32 (all 81 event-10 decks returned) with only the charge-tolerance
and itl4 lines rewritten; the itl4=200 variant must reproduce attempt 34's decks byte-for-byte
wherever attempt 34 ran them."""
from pathlib import Path
import ctypes,glob,hashlib,json,os,re
out=Path(__file__).resolve().parent
parent=out.parents[3]
res=parent/'docs/benchmarks/results'
a32=res/'2026-09-16-cell-current-native-calibration-r2-32';a34=res/'2026-09-22-cell-current-native-calibration-r2-34'
sources=parent/'.superpowers/sdd/2026-08-28-cell-current-validation/native-source-candidate'
manifest=json.loads((out.parents[1]/'fixtures/cell-current/input-manifest-r2-calibration.json').read_text())
sha=lambda p:hashlib.sha256(Path(p).read_bytes()).hexdigest()
exe=Path('/opt/homebrew/Cellar/ngspice/47/bin/ngspice');assert sha(exe)==manifest['ngspice']['executable_sha256']
for s in manifest['sources']:assert sha(sources/s['relative_path'])==s['sha256']
libc=ctypes.CDLL('/usr/lib/libSystem.B.dylib',use_errno=True);libc.clonefile.argtypes=[ctypes.c_char_p,ctypes.c_char_p,ctypes.c_int]
def clone(a,b):
    if libc.clonefile(os.fsencode(a),os.fsencode(b),0)!=0:raise OSError(ctypes.get_errno(),str(b))
def load(a):
    decks={sha(p):p for p in glob.glob(str(a/'native/call-*/deck.cir'))}
    m={}
    for x in json.loads((a/'summary.json').read_text())['invocations']:
        k=x['key'];s=x['state']
        if k['event']==18 and 'deck_sha256' in s:m[(k['kind'],k['slew_index'],k['load_index'],k['level'])]=(decks[s['deck_sha256']],s.get('raw_sha256'))
    return m
p32=load(a32);p34=load(a34);assert len(p32)==81
Q='6.24999999999999942e-23'
rows=[];checked=0
for group,itl,key in [('sweep',i,k) for i in (600,800,5000) for k in sorted(p32) if (k[1],k[2],k[3])==(2,0,0) and k[0]=='calibration']+[('itl',i,k) for i in (1000,2000) for k in sorted(p32)]:
    if True:
        kind,slew,load,level=key
        base=Path(p32[key][0]).read_text()
        deck,n=re.subn(r'chgtol=\S+',f'chgtol={Q}',base);assert n==1
        assert base.count('.option itl4=100\n')==1;deck=deck.replace('.option itl4=100\n',f'.option itl4={itl}\n')
        if itl==200 and key in p34:
            assert deck==Path(p34[key][0]).read_text(),key;checked+=1
        name=f'{group}{itl}/{kind}-s{slew}-l{load}-L{level}'
        d=out/name;d.mkdir(parents=True)
        (d/'deck.cir').write_text(deck)
        for s in manifest['sources']:
            dest=d/'sources'/s['relative_path'];dest.parent.mkdir(parents=True,exist_ok=True);clone(sources/s['relative_path'],dest)
        (d/'home').mkdir();(d/'tmp').mkdir()
        rows.append(dict(name=name,iteration_limit=itl,kind=kind,slew=slew,load=load,level=level,deck_sha256=sha(d/'deck.cir'),
                         attempt32_raw_sha256=p32[key][1],attempt34_raw_sha256=p34.get(key,(None,None))[1]))
(out/'matrix.json').write_text(json.dumps(rows,indent=2)+'\n')
(out/'identities.json').write_text(json.dumps({'ngspice_sha256':sha(exe),'source_files':{s['relative_path']:s['sha256'] for s in manifest['sources']},'attempt34_decks_reproduced':checked},indent=2)+'\n')
print(len(rows),'decks prepared;',checked,'itl4=200 decks match attempt 34 byte-for-byte')
