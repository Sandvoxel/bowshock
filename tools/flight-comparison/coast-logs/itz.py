import csv,numpy as np
from coastlib import *
# GPS
r=list(csv.DictReader(open(log_path('itz_gps.csv'))))
tu=np.array([float(x['UNIXTIME']) for x in r]);H=np.array([float(x['HORZV']) for x in r])*FT;Vz=np.array([float(x['VERTV']) for x in r])*FT
agl=np.array([float(x['Altitude AGL']) for x in r])*FT;alt=np.array([float(x['ALT']) for x in r])*FT
keep=np.concatenate([[True],np.diff(tu)>0]);tu,H,Vz,agl,alt=tu[keep],H[keep],Vz[keep],agl[keep],alt[keep]
tg=np.arange(1774896432.0,1774896462.0,0.1)
Hg=np.interp(tg,tu,H);Vzg=np.interp(tg,tu,Vz);hg=np.interp(tg,tu,agl)-np.interp(1774896431,tu,agl)*0  # AGL col is relative to its own pad (0.3 ft at rest)
Vg=np.hypot(Hg,Vzg)
site=dict(alt=1362.3*FT,T=f2k(65.9),p=97120)
A=Atm(site['p'],site['T'])
M=20.764654718455528;Aref=0.019009447770517062
dtg=0.1
Vs,ng=sg(Vg,dtg,1.1);dV,_=sg(Vg,dtg,1.1,deriv=1)
sing=Vzg/np.maximum(Vg,1)
hmsl=alt_g=np.interp(tg,tu,alt)
hgeo=hmsl-site['alt']
Dg=-dV-gloc(hmsl)*sing
rho=A.rho(hgeo);mach=Vg/A.a(hgeo)
cdg=2*M*Dg/(rho*np.maximum(Vg,1)**2*Aref)
ipk=np.argmax(Vg);print('GPS V peak',tg[ipk],Vg[ipk],mach[ipk])
iap=np.where((tg>tg[ipk])&(Vzg<=0))[0][0];print('GPS apogee (Vz<=0)',tg[iap])
# IMU
q=list(csv.DictReader(open(log_path('itz_baro.csv'))))
ti=np.array([float(x['imu_sample_us']) for x in q])/1e6
az1=np.array([float(x['imu_az_mps2']) for x in q]);az2=np.array([float(x['aux_imu_az_mps2']) for x in q])
i0=np.argmax(az2>11);tl=ti[i0];print('IMU liftoff (aux az>11) at log',tl)
pad=ti<tl-0.1
s1=9.74/az1[pad].mean();s2=9.74/az2[pad].mean();print('IMU pad readings',az1[pad].mean(),az2[pad].mean(),'scales',s1,s2)
tu_=np.arange(ti[0],ti[-1],0.01)
a1=np.interp(tu_,ti,az1)*s1;a2=np.interp(tu_,ti,az2)*s2
a=0.5*(a1+a2)
as_,nA=sg(a,0.01,1.0)
Di=-as_
tim=tu_-tl   # IMU flight time
best=[]
sel_t=(tim>=3.9)&(tim<=19.5)
for tau in np.arange(1774896432.5,1774896434.5,0.05):
    # GPS D at unix = tau+tim
    Dgi=np.interp(tau+tim[sel_t],tg,Dg)
    best.append((np.mean((Dgi-Di[sel_t])**2),tau))
best.sort();print('best tau',best[:4])
tau=best[0][1]
# at several times
for x in [3.9,4.5,6,8,10,12,14,16,18,19.5]:
    i=np.argmin(abs(tim-x));ig=np.argmin(abs(tg-(tau+x)))
    print(x,'V',round(Vg[ig],1),'M',round(mach[ig],3),'D_gps',round(Dg[ig],2),'D_imu',round(Di[i],2),'cd_g',round(cdg[ig],3),'rho',round(rho[ig],3),'h',round(hgeo[ig]))
print('gps apogee flight time',tg[iap]-tau)
