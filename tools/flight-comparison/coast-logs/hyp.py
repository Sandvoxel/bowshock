import csv,numpy as np
from coastlib import *
r=list(csv.reader(open(log_path('hyp_br.csv'))));h=r[0];ix={n.strip():i for i,n in enumerate(h)};d=r[1:]
col=lambda n:np.array([float(l[ix[n]]) for l in d])
t=col('Flight_Time_(s)');up=col('Velocity_Up')*FT;dr=col('Velocity_DR')*FT;cr=col('Velocity_CR')*FT
tilt=col('Tilt_Angle_(deg)');pat=col('Baro_Press_(atm)')*101325;ia=col('Inertial_Altitude')*FT
agl=col('Baro_Altitude_AGL_(feet)')*FT
dt=np.median(np.diff(t));print('dt',dt)
site=dict(alt=1207*FT,T=f2k(94.2),p=97790)
A=Atm(site['p'],site['T'])
pad_p=pat[t<-0.2].mean(); print('pad p BR',pad_p)
hgeo_baro=A.h_from_p(pat*site['p']/pad_p)
hgeo=ia.copy()   # geometric height above pad: BR Inertial_Altitude (baro lags in boost)
tb=3.0; ap=t[(t>5)&(up<=0)][0]; print('apogee (Vup<=0) t',ap)
V=np.sqrt(up**2+dr**2+cr**2)
# V derivative
Vs,n=sg(V,dt,1.0); dV,_=sg(V,dt,1.0,deriv=1)
sing=up/np.maximum(V,1e-9)
hmsl=site['alt']+hgeo
D=-dV-gloc(hmsl)*sing
rho=A.rho(hgeo); mach=V/A.a(hgeo)
cd_t=2*18.60704025952428*D/(rho*V**2*0.015393804002589988)
sel=(t>=tb+0.5)&(t<=ap-1.0)&(V>5)
print(n,sel.sum(),mach[sel].min(),mach[sel].max())
# noise
resV=V-Vs; sigV=np.std(resV[sel]); se=slope_se(sigV,n,dt)
print('sigV',sigV,'slope se',se)
Dm_trend,_=sg(D,dt,5.0)
print('scatter of D/m about 5s trend',np.std((D-Dm_trend)[sel]))
print('D/m range',D[sel].min(),D[sel].max())
print('tilt coast',np.percentile(tilt[sel],[0,50,100]))
pathang=np.degrees(np.arccos(np.clip(sing,-1,1)))
print('pathang',np.percentile(pathang[sel],[0,50,100]))
import numpy as np
for tt in [3.5,5,8,12,16,20,23]:
    i=np.argmin(abs(t-tt));print(tt,round(V[i],1),round(mach[i],3),round(D[i],2),round(cd_t[i],3),tilt[i],round(pathang[i],1))
np.savez('hyp_br_proc.npz',t=t,V=V,D=D,mach=mach,cd=cd_t,sel=sel,rho=rho,hgeo=hgeo,tilt=tilt,pathang=pathang)
print('----- TM')
rt=list(csv.reader(open(log_path('hyp_tm.csv'))));ht=[x.strip() for x in rt[0]];dt_=rt[1:]
# first 'altitude' col is baro; take columns by index
ti={n:i for i,n in reversed(list(enumerate(ht)))}  # duplicates resolved to first occurrence below
first={}
for i,n in enumerate(ht): first.setdefault(n,i)
cf=lambda n:np.array([float(l[first[n]]) if l[first[n]].strip().lower()!='nan' else np.nan for l in dt_])
tm=cf('time');acc=cf('acceleration');hh=cf('height');pr=cf('pressure');st=[l[first['state_name']].strip() for l in dt_]
print('tm dt',np.median(np.diff(tm)))
# align by height vs BR baro agl: grid search
tg=np.arange(1,23,0.02)
best=None
for off in np.arange(-0.6,0.61,0.02):
    e=np.interp(tg,tm+off,hh)-np.interp(tg,t,agl)
    s=np.mean(e**2)
    if best is None or s<best[0]: best=(s,off)
print('TM->BR time offset',best)
off=best[1]
tmb=tm+off
print('TM coast begins',[ (tmb[i]) for i in range(1,len(st)) if st[i]!=st[i-1]][:3], [st[i] for i in range(1,len(st)) if st[i]!=st[i-1]][:3])
# accel-based axial D/m
gw=(tmb>=21.5)&(tmb<=24.0)&(np.interp(tmb,t,V)<20)
Vtm=np.interp(tmb,t,V)
print('V in g window',Vtm[gw].min(),Vtm[gw].max(),'n',gw.sum())
geff=-np.mean(acc[gw]); print('g_eff from apogee window',geff,'std',np.std(acc[gw]),'(g0',G0,')')
selm=(tmb>=tb+0.5)&(tmb<=ap-1.0)
# smooth accel over 1 s (SG order 2) then D/m
accs,nA=sg(acc,0.01,1.0)
scale=G0/geff
Dax=-(accs*scale+G0)
print('scale',scale)
hg_tm=np.interp(tmb,t,hgeo)
rho_tm=A.rho(hg_tm);mach_tm=Vtm/A.a(hg_tm)
M=18.60704025952428;Aref=0.015393804002589988
cd_ax=2*M*Dax/(rho_tm*np.maximum(Vtm,1)**2*Aref)
print('accel noise: raw resid std',np.std((acc-accs)[selm]),'se of 1 s SG value',slope_se(1,1,1) if 0 else np.std((acc-accs)[selm])/np.sqrt(nA))
for tt in [3.5,5,8,12,16,20,23]:
    i=np.argmin(abs(tmb-tt));j=np.argmin(abs(t-tt));print(tt,'Dax',round(Dax[i],2),'Dvel',round(D[j],2),'cd_ax',round(cd_ax[i],3),'cd_v',round(cd_t[j],3))
np.savez('hyp_tm_proc.npz',t=tmb,Dax=Dax,cd=cd_ax,mach=mach_tm,sel=selm,geff=geff)
print('---- baro d2h')
for w in (1.0,2.0):
    hs,_=sg(hgeo,dt,w,order=3,deriv=2)  # 2nd derivative with cubic
    Dh=-hs-gloc(hmsl)
    out=[]
    for tt in [4,6,8,10,12,14,16,18,20]:
        j=np.argmin(abs(t-tt));out.append((tt,round(Dh[j],2),round(D[j],2)))
    print(w,out)
v1,_=sg(hgeo,dt,1.5,order=3,deriv=1)
print('Vup baro vs BR Vup',[ (tt,round(v1[np.argmin(abs(t-tt))],1),round(up[np.argmin(abs(t-tt))],1)) for tt in [4,8,12,16,20]])
