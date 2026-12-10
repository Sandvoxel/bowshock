"""Shared pieces of the supersonic-gap tools: the atmospheres compared, Bowshock's drag on a (Mach, Reynolds number) grid, RASAero II's Aero Plots tables, a point-mass coast.

Used by qu8k_reduce.py, proteus6_reduce.py, atmosphere_soundings.py and terms.py; docs/research/supersonic-gap.md has what they found.
"""
import csv, math, json, bisect, os
R=287.05287; G0=9.80665; RE=6356766.0
LAYERS=[(0.0,288.15,-0.0065,101325.0),(11000.0,216.65,0.0,22632.06),(20000.0,216.65,0.001,5474.889),(32000.0,228.65,0.0028,868.0187),(47000.0,270.65,0.0,110.9063),(51000.0,270.65,-0.0028,66.93887),(71000.0,214.65,-0.002,3.956420)]
def isa(h):
    h=max(-500.0,min(84000.0,h)); hg=RE*h/(RE+h)
    hb,tb,lb,pb=[l for l in LAYERS if hg>=l[0]][-1] if hg>=0 else LAYERS[0]
    dh=hg-hb; t=tb+lb*dh
    p=pb*math.exp(-G0*dh/(R*tb)) if abs(lb)<1e-12 else pb*(t/tb)**(-G0/(R*lb))
    return t,p
def visc(T): return 1.458e-6*T**1.5/(T+110.4)
class BowshockAtm:
    """atmosphere.rs as it is: ISA pressure, ISA temperature plus the site offset at every height"""
    def __init__(s,site,ground_T): s.site=site; s.off=ground_T-isa(site)[0]
    def at(s,z):
        t,p=isa(z); T=max(t+s.off,100.0); return T,p,p/(R*T)
class HydroAtm:
    """hydrostatic from the site's ISA pressure; the offset holds to `hold` m MSL and fades linearly to zero at `top` (None: never). top=11000 is atmosphere.rs now."""
    def __init__(s,site,ground_T,hold=None,top=None):
        s.site=site; s.off=ground_T-isa(site)[0]; s.hold=hold; s.top=top
        s.zs=[site]; s.lnp=[math.log(isa(site)[1])]
        z=site
        while z<86000:
            dz=25.0; Tm=s.T(z+dz/2); g=G0*(RE/(RE+z+dz/2))**2
            s.lnp.append(s.lnp[-1]-g*dz/(R*Tm)); z+=dz; s.zs.append(z)
    def T(s,z):
        t=isa(z)[0]
        if s.top is None: f=1.0
        else:
            lo=s.hold if s.hold is not None else s.site
            f=1.0 if z<=lo else 0.0 if z>=s.top else (s.top-z)/(s.top-lo)
        return max(t+s.off*f,100.0)
    def at(s,z):
        z=max(z,s.site); i=min(int((z-s.site)/25.0),len(s.zs)-2); w=(z-s.zs[i])/25.0
        p=math.exp(s.lnp[i]+w*(s.lnp[i+1]-s.lnp[i])); T=s.T(z); return T,p,p/(R*T)
class SoundingAtm:
    """mean of the 12Z 30 Sep and 00Z 1 Oct 2011 Reno radiosondes (data/reno-2011-09-30.json); above their top a +2.5 K/km continuation"""
    def __init__(s,path=None,keys=('2011-09-30T12Z','2011-10-01T00Z')):
        snd=json.load(open(path or os.path.join(os.path.dirname(os.path.abspath(__file__)),'data','reno-2011-09-30.json')))
        s.pr=[sorted([(z,p/100.0,T/10.0+273.15) for p,z,T in snd[k]]) for k in keys]
    def _i(s,pr,z,i):
        if z<=pr[0][0]:
            T=pr[0][2]+0.0065*(pr[0][0]-z)
            return T if i==2 else pr[0][1]*math.exp(G0*(pr[0][0]-z)/(R*0.5*(T+pr[0][2])))
        k=bisect.bisect_right([a[0] for a in pr],z)
        if k>=len(pr):
            top=pr[-1]; T=top[2]+0.0025*(z-top[0])
            return T if i==2 else top[1]*math.exp(-G0*(z-top[0])/(R*0.5*(T+top[2])))
        a,b=pr[k-1],pr[k]; w=(z-a[0])/(b[0]-a[0])
        return a[2]+w*(b[2]-a[2]) if i==2 else math.exp(math.log(a[1])+w*(math.log(b[1])-math.log(a[1])))
    def at(s,z):
        T=sum(s._i(pr,z,2) for pr in s.pr)/len(s.pr); p=math.exp(sum(math.log(s._i(pr,z,1)) for pr in s.pr)/len(s.pr))*100.0
        return T,p,p/(R*T)
class Grid:
    """Bowshock's Cd on (Mach, log10 Re/m) from `supersonic_gap grid`"""
    def __init__(s,path):
        rows=list(csv.DictReader(open(path)))
        s.machs=sorted({float(r['mach']) for r in rows}); s.res=sorted({round(math.log10(float(r['re_per_m'])),3) for r in rows})
        s.cols=[c for c in rows[0].keys() if c not in('mach','re_per_m')]
        s.d={(float(r['mach']),round(math.log10(float(r['re_per_m'])),3)):{c:float(r[c]) for c in s.cols} for r in rows}
    def at(s,mach,re,col='total'):
        m=min(max(mach,s.machs[0]),s.machs[-1]); l=min(max(math.log10(max(re,1.0)),s.res[0]),s.res[-1])
        i=min(max(bisect.bisect_right(s.machs,m)-1,0),len(s.machs)-2); j=min(max(bisect.bisect_right(s.res,l)-1,0),len(s.res)-2)
        wm=(m-s.machs[i])/(s.machs[i+1]-s.machs[i]); wl=(l-s.res[j])/(s.res[j+1]-s.res[j])
        g=lambda a,b:s.d[(s.machs[a],s.res[b])][col]
        return (1-wm)*((1-wl)*g(i,j)+wl*g(i,j+1))+wm*((1-wl)*g(i+1,j)+wl*g(i+1,j+1))
RAS_TABLES=os.path.join(os.path.dirname(os.path.abspath(__file__)),'rasaero-aero-supersonic.csv')
_ras=None
def ras_labels():
    global _ras
    if _ras is None:
        _ras={}
        for r in csv.DictReader(open(RAS_TABLES)):
            _ras.setdefault(r['label'],[]).append((float(r['mach']),float(r['cd_power_off']),float(r['cd_power_on'])))
    return _ras
class Ras:
    """RASAero II's Aero Plots table of one file (alpha 0, sea-level Reynolds numbers): Cd power-off and power-on against Mach, from rasaero-aero-supersonic.csv"""
    def __init__(s,label):
        rows=ras_labels()[label]
        s.m=[r[0] for r in rows]; s.off=[r[1] for r in rows]; s.on=[r[2] for r in rows]
    def at(s,mach,on=False):
        v=s.on if on else s.off
        i=min(max(bisect.bisect_right(s.m,mach)-1,0),len(s.m)-2); w=(mach-s.m[i])/(s.m[i+1]-s.m[i])
        return v[i]+w*(v[i+1]-v[i])

def coast(h0,v0,mass,aref,site,atm,cd,dt=0.01,tmax=300,trace=None,t0=0.0):
    """A point mass straight up from h0 (m above the site) at v0 (m/s): (apogee m above the site, time s). cd(mach, reynolds per metre)."""
    h,v,t=h0,v0,0.0
    while v>0 and t<tmax:
        T,p,rho=atm.at(site+h); a=math.sqrt(1.4*R*T); g=G0*(RE/(RE+site+h))**2
        D=0.5*rho*v*v*aref*cd(v/a,rho*v/visc(T))
        if trace is not None: trace.append((t0+t,v,h))
        v+=-(g+D/mass)*dt; h+=v*dt; t+=dt
    return h,t
