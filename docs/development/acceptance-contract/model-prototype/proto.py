"""Calibration-only prototype of interpolation methods, graded by the approved acceptance limits.
Predict the five in-between calibration points of each event from its four outer corners."""
import json,sys,numpy as np,collections
curves=collections.defaultdict(dict)
for l in open('../contract-facts/curves.jsonl'):
    c=json.loads(l);p=np.array(c['points'])
    t=p[:,0].copy()
    for i in range(1,len(t)):            # separate duplicate (jump) times by 1e-20 s
        if t[i]<=t[i-1]: t[i]=t[i-1]+1e-20
    c['t'],c['v']=t,p[:,1];curves[c['event']][(c['slew_index'],c['load_index'])]=c
DT=0.05e-12
def grid(c): return np.arange(c['window_s'][0],c['window_s'][1],DT)
def base(tg,ini,fin): return np.where(tg<0,ini,fin)
def sample(c,tg): return np.interp(tg,c['t'],c['v'])
def weights(u,v): return [(1-u)*(1-v),u*(1-v),(1-u)*v,u*v]
CORNERS=[(0,0),(2,0),(0,2),(2,2)]
def predict_pointwise(ev,w,tg):
    I=sum(wi*sample(ev[k],tg) for wi,k in zip(w,CORNERS))
    return I,sum(wi*ev[k]['initial_a'] for wi,k in zip(w,CORNERS)),sum(wi*ev[k]['final_a'] for wi,k in zip(w,CORNERS))
NF=20001
def predict_quantile(ev,w,tg):
    f=np.linspace(0,1,NF);Ts=[];Qs=[];As=[]
    for k in CORNERS:
        c=ev[k];I=sample(c,tg);e=I-base(tg,c['initial_a'],c['final_a'])
        C=np.concatenate([[0],np.cumsum(0.5*(np.abs(e[1:])+np.abs(e[:-1]))*DT)]);A=C[-1]
        Cs=C+np.arange(len(C))*A*1e-12       # strictly increasing
        T=np.interp(f*Cs[-1],Cs,tg);S=np.concatenate([[0],np.cumsum(0.5*(e[1:]+e[:-1])*DT)])
        Q=np.interp(T,tg,S)                  # signed charge delivered by fraction f
        Ts.append(T);Qs.append(Q);As.append(A)
    T=sum(wi*Ti for wi,Ti in zip(w,Ts));Q=sum(wi*Qi for wi,Qi in zip(w,Qs))
    T=np.maximum.accumulate(T)
    ini=sum(wi*ev[k]['initial_a'] for wi,k in zip(w,CORNERS));fin=sum(wi*ev[k]['final_a'] for wi,k in zip(w,CORNERS))
    Tu,idx=np.unique(T,return_index=True);Qu=Q[idx]
    Sg=np.interp(tg,Tu,Qu,left=Qu[0],right=Qu[-1])  # signed cumulative excess on the grid
    e=np.gradient(Sg,DT)
    return base(tg,ini,fin)+e,ini,fin
def avg10(I): k=int(round(10e-12/DT));return np.convolve(I,np.ones(k)/k,mode='same')
def measures(tg,I,ini,fin):
    B=base(tg,ini,fin);e=I-B
    E=1.8*np.trapezoid(I,tg);X=1.8*np.trapezoid(e,tg);C=np.concatenate([[0],np.cumsum(0.5*(np.abs(e[1:])+np.abs(e[:-1]))*DT)]);A=C[-1]
    q=lambda fr: tg[np.searchsorted(C,fr*A)] if A>0 else None
    return dict(E=E,X=X,A=A,t=[q(.1),q(.5),q(.9)],P=np.max(np.abs(avg10(I)-B)),ini=ini,fin=fin,Rb=abs(fin-ini)*(tg[-1]-tg[0]))
def grade(tg,Ip,mp,Ir,mr):
    Qn=max(mr['A'],0.1e-15);g={}
    g['energy']=abs(mp['E']-mr['E'])<=0.1*1.8*Qn
    g['excess']=abs(mp['X']-mr['X'])<=0.1*1.8*Qn
    g['shape']=np.trapezoid(np.abs(Ip-Ir),tg)<=0.2*Qn
    g['peak']=np.max(np.abs(avg10(Ip)-avg10(Ir)))<=max(10e-6,0.2*mr['P'])
    elig=mr['A']>max(0.02e-15,10*mr['Rb'])
    if elig:
        lim=max(20e-12,0.1*(mr['t'][2]-mr['t'][0]))
        g['timing']=mp['t'][0] is not None and all(abs(a-b)<=lim for a,b in zip(mp['t'],mr['t']))
    g['idle']=all(abs(a-b)<=max(0.1*abs(b),1e-9) for a,b in [(mp['ini'],mr['ini']),(mp['fin'],mr['fin'])])
    return g
methods={'pointwise':predict_pointwise,'quantile':predict_quantile}
res={m:collections.Counter() for m in methods};n=collections.Counter();cellres=collections.defaultdict(collections.Counter)
man=json.load(open('../../fixtures/cell-current/input-manifest-r2-calibration.json'))
cell={e['id']:e['cell'].replace('sky130_fd_sc_hd__','') for e in man['events']}
for evid,ev in sorted(curves.items()):
    tg=grid(ev[(0,0)])
    for s,l in [(1,0),(1,2),(0,1),(2,1),(1,1)]:
        ref=ev[(s,l)];Ir=sample(ref,tg);mr=measures(tg,Ir,ref['initial_a'],ref['final_a']);w=weights(s/2,l/2)
        for m,fn in methods.items():
            Ip,ini,fin=fn(ev,w,tg);g=grade(tg,Ip,measures(tg,Ip,ini,fin),Ir,mr)
            for k,v in g.items(): res[m][k]+=v
            res[m]['ALL']+=all(g.values());cellres[(m,cell[evid])]['ALL']+=all(g.values())
        n['points']+=1;n[cell[evid]]+=1
    print(evid,end=' ',flush=True)
print()
for m in methods:
    print(m,{k:f'{v}/{n["points"]}' for k,v in res[m].items()})
    print('   per cell ALL:',{c:f"{cellres[(m,c)]['ALL']}/{n[c]}" for c in ['inv_1','nand2_1','mux2_2','clkbuf_16','edfxtp_1']})
