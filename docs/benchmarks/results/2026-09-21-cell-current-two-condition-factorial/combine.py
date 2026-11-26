from pathlib import Path
import json,itertools,hashlib
out=Path(__file__).resolve().parent;curves={}
for phase in ['two-condition-refinement','two-condition-compact','two-condition-confirmation']:
 for c in json.loads((out.parent/phase/'component-request.json').read_text())['curves']:
  if c['name'] in curves:
   assert Path(c['path']).read_bytes()==Path(curves[c['name']]['path']).read_bytes(),c['name']
  curves[c['name']]=c
pairs=[[a,b] for a,b in itertools.combinations(sorted(curves),2) if a.split('-')[0]==b.split('-')[0]]
(out/'combined-request.json').write_text(json.dumps({'curves':list(curves.values()),'pairs':pairs})+'\n')
print(len(curves),'unique curves',len(pairs),'pairs')
