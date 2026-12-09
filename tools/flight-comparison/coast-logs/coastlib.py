import json, csv, os, sys, numpy as np
def _env_dir(var, what):
    d = os.environ.get(var)
    if not d: sys.exit(f"{var} is not set: it is {what} (see README.md)")
    return d
def log_path(name):
    """A raw flight log: `name` in the directory `LFL_LOGS` (downloaded by fetch-logs.sh)."""
    return os.path.join(_env_dir('LFL_LOGS', 'the directory of the raw flight logs'), name)
def ref_path(stem):
    """OpenRocket's harness output for the .ork `stem`: `LFL_REF` is the `ref` directory tools/flight-comparison/run.sh fills."""
    return os.path.join(_env_dir('LFL_REF', "OpenRocket's harness output (the <workdir>/ref of tools/flight-comparison/run.sh)"), stem + '.json')
from scipy.signal import savgol_filter
R=287.05; G0=9.80665; RE=6371000.0; GAM=1.4; L=0.0065
FT=0.3048
def f2k(f): return (f-32)/1.8+273.15
class Atm:
    """ISA lapse (-6.5 K/km) with constant offset so T(pad)=pad temp; pressure scaled to pad pressure."""
    def __init__(s,p0,T0): s.p0=p0; s.T0=T0; s.k=G0/(R*L)
    def T(s,h): return s.T0-L*h
    def p(s,h): return s.p0*(s.T(h)/s.T0)**s.k
    def rho(s,h): return s.p(h)/(R*s.T(h))
    def a(s,h): return np.sqrt(GAM*R*s.T(h))
    def h_from_p(s,p): return (s.T0-s.T0*(p/s.p0)**(1/s.k))/L
def gloc(hmsl): return G0*(RE/(RE+hmsl))**2
def sg(x,dt,win,order=2,deriv=0):
    n=int(round(win/dt)); n+=(n%2==0)
    return savgol_filter(x,n,order,deriv=deriv,delta=dt,mode='interp'),n
def or_coast(stem,simname,burnout=None):
    d=json.load(open(ref_path(stem)))
    sim=[x for x in d['simulations'] if x['name']==simname and x['variant']=='wind'][0]
    cfg=[c for c in d['configs'] if c['id']==sim['config']][0]
    S=sim['results']['series']; tap=sim['results']['time_to_apogee_s']
    ev=[e for e in sim['results']['events'] if e['type']=='Motor burnout']
    tb=ev[0]['time_s'] if ev else None
    t=np.array([s['t'] for s in S]);th=np.array([s['thrust'] for s in S]);vz=np.array([s['vz'] for s in S])
    m=np.array([s['mach'] for s in S]);cd=np.array([s['cd'] for s in S])
    sel=(th==0)&(t>tb)&(t<tap)&(vz>0)
    return cfg,sim,tb,tap,m[sel],cd[sel],t[sel]
def binit(mach,cd,orm,orcd,width=0.05):
    lo=np.floor(min(mach.min(),orm.min())/width)*width
    hi=np.ceil(max(mach.max(),orm.max())/width)*width
    rows=[]
    for a in np.arange(lo,hi-1e-9,width):
        b=a+width
        s=(mach>=a)&(mach<b); so=(orm>=a)&(orcd>-1)&(orm<b)
        n=int(s.sum())
        if n==0 and so.sum()==0: continue
        mu=cd[s].mean() if n else np.nan; sd=cd[s].std(ddof=1) if n>1 else np.nan
        om=orcd[so].mean() if so.sum() else np.nan
        rows.append((round(a,2),round(b,2),n,mu,sd,om,mu/om if n and so.sum() else np.nan))
    return rows
def write_csv(path,rows):
    with open(path,'w') as f:
        f.write('mach_lo,mach_hi,n,cd_eff_mean,cd_eff_std,or_cd_mean,ratio\n')
        for r in rows:
            f.write(f'{r[0]:.2f},{r[1]:.2f},{r[2]},'+','.join('' if np.isnan(x) else f'{x:.4f}' for x in r[3:])+'\n')
def table_md(rows):
    s='| Mach bin | n | Cd_eff mean | Cd_eff std | OR Cd | ratio |\n|---|---|---|---|---|---|\n'
    for r in rows:
        f=lambda x:'-' if np.isnan(x) else f'{x:.3f}'
        s+=f'| {r[0]:.2f}-{r[1]:.2f} | {r[2]} | {f(r[3])} | {f(r[4])} | {f(r[5])} | {f(r[6])} |\n'
    return s
def slope_se(resid_sigma,n,dt):
    return resid_sigma/(dt*np.sqrt(n*(n*n-1)/12.0))
