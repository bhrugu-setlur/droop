"""Read-only replica of the revision-9 primary cluster detector for analysis only."""
import numpy as np
W=1e-15; H=W/2; CUR=1e-6; TL=1e-13
def read_raw(path):
    b=open(path,'rb').read(); i=b.index(b'Binary:\n')+8
    hdr=b[:i].decode(); nv=int([l for l in hdr.splitlines() if l.startswith('No. Variables')][0].split(':')[1])
    names=[]; lines=hdr.splitlines(); k=lines.index('Variables:')
    for l in lines[k+1:k+1+nv]: names.append(l.split()[1])
    a=np.frombuffer(b[i:],dtype='<f8'); a=a[:len(a)//nv*nv].reshape(-1,nv)
    return names,a
def val(t,y,x): return float(np.interp(x,t,y))
def exceeds(t,y,i,thr=CUR):
    s,e=t[i],t[i+1]; ls=(val(t,y,s-H)-val(t,y,s-W))/H; rs=(val(t,y,e+W)-val(t,y,e+H))/H; d=y[i+1]-y[i]
    return abs(d-ls*(e-s))>thr and abs(d-rs*(e-s))>thr
def primary_groups(t,y,lo,hi):
    g=[]; steps=[]
    for i in range(len(t)-1):
        if t[i+1]<lo or t[i]>hi: continue
        if t[i+1]-t[i]<=W and abs(y[i+1]-y[i])>CUR and exceeds(t,y,i):
            steps.append(i)
            if g and t[i]-g[-1][1]<=TL: g[-1][1]=t[i+1]; g[-1][2].append(i)
            else: g.append([t[i],t[i+1],[i]])
    return g
