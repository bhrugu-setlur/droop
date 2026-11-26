"""Diagnostic shift sweep on the production comparator's failing local curves.
This minimizes observed error for diagnosis only, never for accepting a reference.
"""
import json
from pathlib import Path
import numpy as np
root=Path(__file__).parent
rows=[]
for line in (root/'production-local.jsonl').read_text().splitlines():
 r=json.loads(line)
 print('case',r['event'],r['slew'],r['load'])
 for i,p in enumerate(r['smooth_failure_peaks']):
  if p['kind']=='jump':
   bad=[]
   for j in p['jumps']:
    d=max(abs(j['left_limits'][0]-j['left_limits'][1]),abs(j['right_limits'][0]-j['right_limits'][1]))
    if d>1e-6:bad.append(dict(j,difference_uA=d*1e6))
   print('  JUMP',bad)
   rows.append({'case':[r['event'],r['slew'],r['load']],'kind':'jump','bad_jumps':bad})
   continue
  a=np.array(p['mapped_local']);b=np.array(p['fine_local']);c=p['peak_time_s']
  # Relative femtoseconds and microamps avoid precision loss in the sweep.
  ta=(a[:,0]-c)*1e15; ya=a[:,1]*1e6;tb=(b[:,0]-c)*1e15;yb=b[:,1]*1e6
  def err(sh):
   g=np.unique(np.r_[ta+sh,tb,-2000,2000]);g=g[(g>=-2000)&(g<=2000)]
   right=np.abs(np.interp(g,ta+sh,ya)-np.interp(g,tb,yb))
   left=np.abs(np.interp(-g,(-ta-sh)[::-1],ya[::-1])-np.interp(-g,(-tb)[::-1],yb[::-1]))
   return float(max(np.max(right),np.max(left)))
  best=min((err(sh),float(sh)) for sh in np.linspace(-30,30,3001))
  anchors=np.array(p['anchors']);k=np.searchsorted(anchors[:,1],c)
  near=anchors[max(0,k-1):min(len(anchors),k+1)]
  out={'case':[r['event'],r['slew'],r['load']],'kind':'smooth','index':i,'production_peak_uA':p['maximum_smooth_difference_a']*1e6,'peak_time_ps':c*1e12,'local_zero_shift_uA':err(0),'best_local_residual_uA':best[0],'best_shift_fs':best[1],'nearby_anchors_ps':(near*1e12).tolist(),'local_jump_counts':[len(p['mapped_local_jumps']),len(p['fine_local_jumps'])]}
  rows.append(out);print(' ',json.dumps(out))
(root/'shift-analysis.json').write_text(json.dumps(rows,indent=2)+'\n')
