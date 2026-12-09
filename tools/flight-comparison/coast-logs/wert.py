import csv,numpy as np
from coastlib import *
def load(f):
    r=list(csv.reader(open(f)));h=[x.strip() for x in r[0]];first={}
    for i,n in enumerate(h): first.setdefault(n,i)
    d=r[1:]
    f_=lambda n:np.array([float(l[first[n]]) if l[first[n]].strip().lower() not in('nan','') else np.nan for l in d])
    st=np.array([l[first['state_name']].strip() for l in d])
    out={n:f_(n) for n in ['time','acceleration','pressure','height','speed']}
    out['st']=st
    # dedupe repeated timestamps (keep first), enforce increasing
    keep=np.concatenate([[True],np.diff(out['time'])>0])
    return {k:v[keep] for k,v in out.items()}
TM=load(log_path('2022-06-24-serial-5115-flight-0001-TeleMetrum.csv'))
TG=load(log_path('2022-06-24-serial-6583-flight-0003-TeleMega.csv'))
site=dict(alt=4596*FT,T=f2k(93.2),p=86444)
A=Atm(site['p'],site['T'])
M=14.736839288949465;Aref=0.015327901242699303
def uniform(d,tmax):
    t=np.arange(-0.3,tmax,0.01)
    return t,{k:np.interp(t,d['time'],d[k]) for k in ['acceleration','pressure','height','speed']}
# TeleMetrum
t,x=uniform(TM,240)
dt=0.01
pad_p=np.nanmean(x['pressure'][t<-0.1]); print('TM pad p',pad_p)
hgeo=A.h_from_p(x['pressure']*site['p']/pad_p)
ap_i=np.where((t>20)&(x['speed']<=0.01))[0][0]; ap=t[ap_i]; print('apogee (speed<=0) t',ap)
# median filter the pressure spike? ejection at 29.59 is outside window
tb=4.9
# gravity offset window: speed<12 m/s, before ap
gw=(t>=ap-2.0)&(t<=ap)&(x['speed']<12)
print('g window n',gw.sum(),'acc mean',x['acceleration'][gw].mean(),'std',x['acceleration'][gw].std())
geff=-x['acceleration'][gw].mean()
accs,nA=sg(x['acceleration'],dt,1.0)
for name,Dax in [('scale',-(accs*G0/geff+G0)),('offset',-(accs+geff))]:
    pass
Dax_s=-(accs*G0/geff+G0); Dax_o=-(accs+geff)
V=x['speed']
mach=V/A.a(hgeo); rho=A.rho(hgeo)
sel=(t>=tb+0.5)&(t<=ap-1.0)&(V>3)
print('coast sel n',sel.sum(),'mach',mach[sel].min(),mach[sel].max(),'t',t[sel].min(),t[sel].max())
cd=lambda Dm:2*M*Dm/(rho*np.maximum(V,1)**2*Aref)
# vertical speed derivative cross check
dV,_=sg(V,dt,1.0,deriv=1); Dv=-dV-gloc(site['alt']+hgeo)
print('speed noise',np.std((V-sg(V,dt,1.0)[0])[sel]),' acc resid sigma',np.std((x['acceleration']-accs)[sel]))
for tt in [5.5,6,8,10,14,18,22,26,28]:
    i=np.argmin(abs(t-tt));print(tt,round(V[i],1),round(mach[i],3),'Dax_s',round(Dax_s[i],2),'Dax_o',round(Dax_o[i],2),'Dv',round(Dv[i],2),'cd',round(cd(Dax_s)[i],3),round(cd(Dax_o)[i],3),round(cd(Dv)[i],3),'rho',round(rho[i],3),'hgeo',round(hgeo[i]))
np.savez('wert_proc.npz',t=t,V=V,mach=mach,rho=rho,Dax_s=Dax_s,Dax_o=Dax_o,Dv=Dv,sel=sel,hgeo=hgeo,geff=geff,ap=ap)
