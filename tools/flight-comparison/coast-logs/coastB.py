import numpy as np, json, sys
from coastlib import log_path, ref_path
from scipy.signal import savgol_coeffs
G=9.80665; FT=0.3048
def isaT(H): return 288.15-0.0065*H
def isap(H): return 101325*(1-0.0065*H/288.15)**5.25588
F=[
 dict(id='und-2023-03-05',files={'P':'m0305_P.csv','S':'m0305_S.csv'},ork='und2023_FRR_nose_shift_2023-03-09',sim='L1420-FRR',alt=753,tf=48.6,drogue={'P':20.60,'S':20.70},burn=3.24),
 dict(id='und-2023-04-02',files={'P':'m0402_P.csv','S':'m0402_S.csv'},ork='und2023_V3_2023-03-22',sim='L1420',alt=1119,tf=67.5,drogue={'P':18.95,'S':19.00},burn=3.24),
 dict(id='und-2024-fullscale',files={'P':'f24_P.csv','S':'f24_S.csv'},ork='und2024_L1420_Emergency_2024-03-03',sim='Full-Scale Launch Conditions (3/2/24)',alt=902,tf=43.8,drogue={'P':17.15,'S':17.25},burn=3.24),
 dict(id='und-2024-scale',files={'P':'s24.csv'},ork='und2024_scale_post_analysis_new_motor',sim='5 foot rail, H182R',alt=730,tf=34.7,drogue={'P':7.10},burn=1.2),
]
W=int(sys.argv[1]) if len(sys.argv)>1 else 21
OUT=len(sys.argv)<=2
dt=0.05
c0=savgol_coeffs(W,2,deriv=0,delta=dt,use='dot'); c1=savgol_coeffs(W,2,deriv=1,delta=dt,use='dot'); c2=savgol_coeffs(W,2,deriv=2,delta=dt,use='dot')
res={}
for f in F:
    ft=(f['tf']-32)/1.8+273.15
    dT=ft-isaT(f['alt']*FT)
    orf=json.load(open(ref_path(f['ork'])))
    sims=[s for s in orf['simulations'] if s['name']==f['sim'] and s['variant']=='wind']; assert len(sims)==1
    s=sims[0]; cfg=[c for c in orf['configs'] if c['id']==s['config']][0]
    m=cfg['burnout_mass_kg']; A=cfg['reference_area']
    ser=s['results']['series']; tt=np.array([x['t'] for x in ser]); th=np.array([x['thrust'] for x in ser]); cd=np.array([np.nan if x['cd'] is None else x['cd'] for x in ser],float); mach=np.array([np.nan if x['mach'] is None else x['mach'] for x in ser],float); vz=np.array([x['v'] for x in ser])
    tap=s['results']['time_to_apogee_s']; tb=tt[th>0].max()
    sel=(th==0)&(tt>tb)&(tt<tap)&np.isfinite(cd)&(cd>0)
    orM,orC=mach[sel],cd[sel]
    meta=dict(dT=dT,m=m,A=A,tb_or=tb,tap_or=tap,cfg=cfg['id'],launch=cfg['launch_mass_kg'],apo_or=s['results']['apogee_m'],vmax_or=s['results']['max_velocity_ms'])
    rows={}
    for k,fn in f['files'].items():
        d=np.genfromtxt(log_path(fn),delimiter=',',skip_header=1); t=d[:,0]; hi=d[:,1]*FT
        H=f['alt']*FT+hi
        fac=(isaT(H)+dT)/isaT(H)
        z=np.concatenate([[0],np.cumsum(0.5*(fac[1:]+fac[:-1])*np.diff(hi))])   # geometric height
        # vertical velocity & accel from windows
        n=len(t); v=np.full(n,np.nan); a=np.full(n,np.nan); rm=np.full(n,np.nan)
        h2=W//2
        for i in range(h2,n-h2):
            seg=z[i-h2:i+h2+1]; v[i]=c1@seg; a[i]=c2@seg; rm[i]=np.max(np.abs(seg-c0@seg*0-np.polyval(np.polyfit(t[i-h2:i+h2+1]-t[i],seg,2),t[i-h2:i+h2+1]-t[i])))
        # velocity peak in first 7s
        w=(t<(3.4 if f['id']=='und-2024-fullscale' else 7))&np.isfinite(v); ip=np.argmax(np.where(w,v,-1e9)); tp=t[ip]
        t0=tp+0.5+h2*dt   # window fully after peak+0.5 s
        if f['id']=='und-2024-fullscale': t0=max(t0,4.5)  # baro transient 3.4-4.0 s at burnout; window must start after it
        t1=min(f['drogue'][k]-1.0,f['drogue'][k]-0.5-h2*dt)
        ok=(t>=t0)&(t<=t1)&np.isfinite(a)
        dm=-(a[ok]+G)
        V=v[ok]; Hh=H[ok]
        rho=isap(Hh)/(287.05*(isaT(Hh)+dT)); T=isaT(Hh)+dT
        cdeff=2*m*dm/(rho*V**2*A); M=V/np.sqrt(1.4*287.05*T)
        rows[k]=dict(t=t[ok],M=M,cd=cdeff,dm=dm,V=V,tp=tp,vp=v[ip],t0=t0,t1=t1,nrej=0,
          rm=np.nanmedian(rm[(t>=t0)&(t<=t1)]), sig_a=None, rho=rho)
        # noise in a from residual sigma_h: sigma_h~ rm / ... use rms residual of quad fit
        r=[]
        for i in np.where(ok)[0]:
            seg=z[i-h2:i+h2+1]; tt_=t[i-h2:i+h2+1]-t[i]; p=np.polyfit(tt_,seg,2); r.append(np.std(seg-np.polyval(p,tt_),ddof=3))
        rows[k]['sig_h']=float(np.median(r)); rows[k]['sig_a']=float(np.median(r)*np.linalg.norm(c2))
    res[f['id']]=(f,meta,rows,orM,orC)
    # bins
    edges=np.round(np.arange(0.0,1.0,0.05),2)
    allM=np.concatenate([r['M'] for r in rows.values()]); allC=np.concatenate([r['cd'] for r in rows.values()])
    lines=[]; csv=['mach_lo,mach_hi,n,cd_eff_mean,cd_eff_std,or_cd_mean,ratio,n_indep,cd_eff_sem,cd_eff_wmean,cd_eff_median']
    allD=np.concatenate([r['dm'] for r in rows.values()]); allQ=np.concatenate([r['rho']*r['V']**2*A/(2*m) for r in rows.values()])
    for lo in edges:
        hi_=lo+0.05; b=(allM>=lo)&(allM<hi_); ob=(orM>=lo)&(orM<hi_)
        if b.sum()==0: continue
        nn=b.sum(); mean=allC[b].mean(); sd=allC[b].std(ddof=1) if nn>1 else float('nan')
        orm=orC[ob].mean() if ob.sum() else float('nan')
        # independent windows: samples spanned in time / window length per logger
        nind=0
        for r in rows.values():
            bb=(r['M']>=lo)&(r['M']<hi_)
            if bb.sum(): nind+=max(1,bb.sum()*dt/(W*dt))
        csv.append(f"{lo:.2f},{hi_:.2f},{nn},{mean:.4f},{sd:.4f},{orm:.4f},{mean/orm:.3f},{nind:.1f},{sd/np.sqrt(max(nind,1)):.4f},{allD[b].sum()/allQ[b].sum():.4f},{np.median(allC[b]):.4f}")
    if OUT: open(f"coast_{f['id']}"+('' if W==21 else f'_w{W}')+".csv",'w').write('\n'.join(csv)+'\n')
    print('==',f['id'],'W',W,meta)
    for k,r in rows.items():
        print(k,'vpeak %.1f m/s at t=%.2f; coast window centers %.2f-%.2f n=%d rej=%d sig_h=%.3f m sig_a=%.3f m/s2; Mach %.2f-%.2f; dm range %.2f-%.2f'%(r['vp'],r['tp'],r['t0'],r['t1'],len(r['t']),r['nrej'],r['sig_h'],r['sig_a'],r['M'].min(),r['M'].max(),r['dm'].min(),r['dm'].max()))
    print('\n'.join(csv))
    # P vs S
    if len(rows)==2:
        P,S=rows['P'],rows['S']; common=np.intersect1d(np.round(P['t'],2),np.round(S['t'],2))
        ip=np.isin(np.round(P['t'],2),common); is_=np.isin(np.round(S['t'],2),common)
        dd=P['dm'][ip]-S['dm'][is_]
        print('P-S dm diff mean %.3f sd %.3f (per-logger sd %.3f) m/s2, mean dm %.2f; cd P mean %.4f S mean %.4f'%(dd.mean(),dd.std(),dd.std()/np.sqrt(2),P['dm'][ip].mean(),P['cd'][ip].mean(),S['cd'][is_].mean()))
import pickle; pickle.dump({k:(v[0],v[1],{kk:{a:b for a,b in vv.items()} for kk,vv in v[2].items()},v[3],v[4]) for k,v in res.items()},open(f'coastB_{W}.pkl','wb'))
