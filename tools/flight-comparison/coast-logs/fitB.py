import numpy as np, json, pickle, sys
from coastlib import log_path, ref_path
DA0=float(sys.argv[1]);DA1=float(sys.argv[2]);MS=float(sys.argv[3])
from scipy.optimize import least_squares
exec(open('coastB.py').read().split("res={}")[0].replace("W=int(sys.argv[1]) if len(sys.argv)>1 else 21","W=21"))
out={}
for f in F:
    orf=json.load(open(ref_path(f['ork'])))
    s=[x for x in orf['simulations'] if x['name']==f['sim'] and x['variant']=='wind'][0]
    cfg=[c for c in orf['configs'] if c['id']==s['config']][0]; m=cfg['burnout_mass_kg']*MS; A=cfg['reference_area']
    ser=s['results']['series']
    g=lambda k:np.array([np.nan if x[k] is None else x[k] for x in ser],float)
    tt,th,cd,mach=g('t'),g('thrust'),g('cd'),g('mach')
    tb=tt[th>0].max(); tap=s['results']['time_to_apogee_s']
    sel=(th==0)&(tt>tb)&(tt<tap)&np.isfinite(cd)&(cd>0)
    ft=(f['tf']-32)/1.8+273.15; dT=ft-isaT(f['alt']*FT)
    for k,fn in f['files'].items():
        d=np.genfromtxt(log_path(fn),delimiter=',',skip_header=1); t=d[:,0]; hi=d[:,1]*FT
        H=f['alt']*FT+hi; fac=(isaT(H)+dT)/isaT(H)
        z=np.concatenate([[0],np.cumsum(0.5*(fac[1:]+fac[:-1])*np.diff(hi))])
        dd=pickle.load(open('coastB_21.pkl','rb'))[f['id']][2][k]
        tp=dd['tp']; 
        a0=tp+0.5; 
        if f['id']=='und-2024-fullscale': a0=max(a0,4.0)
        a1=f['drogue'][k]-1.0+DA1
        a0+=DA0
        w=(t>=a0)&(t<=a1); tw=t[w]; zw=z[w]
        Hf=lambda zz: f['alt']*FT+np.interp(zz,z,hi)  # indicated-> pressure altitude H
        def sim(p,nsub=1):
            z0,v0,c0,c1=p; zz=z0; v=v0; zs=[]; dts=0.05/nsub; ts=np.arange(len(tw)*nsub)
            for i in range(len(tw)*nsub):
                if i%nsub==0: zs.append(zz)
                def acc(zq,vq):
                    Hq=f['alt']*FT+np.interp(zq,z,hi) if False else f['alt']*FT+zq/ np.mean(fac[w])
                    Tq=isaT(Hq)+dT; rho=isap(Hq)/(287.05*Tq); M=abs(vq)/np.sqrt(1.4*287.05*Tq)
                    return -G-np.sign(vq)*rho*vq*vq*A*(c0+c1*(M-0.3))/(2*m)
                # RK4
                k1v=acc(zz,v); k1z=v
                k2v=acc(zz+.5*dts*k1z,v+.5*dts*k1v); k2z=v+.5*dts*k1v
                k3v=acc(zz+.5*dts*k2z,v+.5*dts*k2v); k3z=v+.5*dts*k2v
                k4v=acc(zz+dts*k3z,v+dts*k3v); k4z=v+dts*k3v
                zz+=dts/6*(k1z+2*k2z+2*k3z+k4z); v+=dts/6*(k1v+2*k2v+2*k3v+k4v)
            return np.array(zs)
        for npar in (1,2):
            def r(p):
                q=[p[0],p[1],p[2],p[3] if npar==2 else 0.0]
                return sim(q)-zw
            v0g=np.gradient(zw,tw)[0]
            p0=[zw[0],v0g,0.5]+([0.0] if npar==2 else [])
            sol=least_squares(lambda p:r(p),p0,x_scale=[1,1,.1]+([.1] if npar==2 else []))
            J=sol.jac; res=sol.fun; sig=np.std(res,ddof=len(p0)); cov=np.linalg.inv(J.T@J)*sig**2
            # velocities for Mach range
            vv=np.gradient(sim([sol.x[0],sol.x[1],sol.x[2],sol.x[3] if npar==2 else 0]),tw)
            Tq=isaT(f['alt']*FT+zw/np.mean(fac[w]))+dT; Mq=vv/np.sqrt(1.4*287.05*Tq)
            lo,hi_=Mq.min(),Mq.max()
            # OR Cd average over the same Mach range of speeds (>=0.2)
            om=(mach>=max(lo,0.0))&(mach<=hi_)&sel
            ordr=np.nanmean(cd[om]) if om.any() else np.nan
            # drag-weighted measurement: report Cd at M=0.3 (c0), slope
            print(f"{f['id']} {k} npar={npar} window {a0:.2f}-{a1:.2f} Cd(M=0.3)={sol.x[2]:.3f}+-{np.sqrt(cov[2,2]):.3f}"+(f" slope/M={sol.x[3]:.3f}+-{np.sqrt(cov[3,3]):.3f}" if npar==2 else "")+f" resid_sd={sig:.3f} m, M {lo:.2f}-{hi_:.2f}, v0={sol.x[1]:.1f}, OR mean Cd same M-range {ordr:.3f}, OR Cd(0.3)={np.interp(0.3,np.sort(mach[sel]),cd[sel][np.argsort(mach[sel])]):.3f}")
