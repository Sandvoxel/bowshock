#!/usr/bin/env python3
"""The atmosphere above a launch site against radiosondes: the density error of each way of carrying the site's temperature upward.

  atmosphere_soundings.py fetch <dir>      # downloads the period-of-record files of the stations below from NOAA's Integrated Global Radiosonde Archive v2
                                           #   (https://www.ncei.noaa.gov/data/integrated-global-radiosonde-archive/access/data-por/<station>-data.txt.zip, 37-97 MB each)
                                           #   and keeps the soundings of January, April, July and October 2010-2019, days 3, 9, 15, 21 and 27, 00 and 12 UTC: <dir>/samples.json
  atmosphere_soundings.py score <dir>      # Markdown tables: model density less the sounding's, mean / rms %, by height above the station

Each sounding's surface level is the site (its height and temperature are all the model is given). Options scored: the model before 2026-12 (ISA pressure at the geometric
height, ISA temperature plus the site's offset at every height), hydrostatic with the offset at every height, hydrostatic with the offset fading linearly to zero at 8, 11
(atmosphere.rs now) or 15 km, the offset held for 1.5 km before it fades, and the chosen one started from the sounding's own surface pressure. Dry air in the model and in
the sounding's density (humidity is under 1 % of the density).
"""
import collections
import io
import os
import sys
import zipfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from gaplib import *  # noqa: E402,F403

NAMES = {"USM00072489": "Reno NV", "USM00072388": "Las Vegas NV", "USM00072364": "Santa Teresa NM", "USM00072469": "Denver CO", "USM00072764": "Bismarck ND",
         "USM00072528": "Buffalo NY", "USM00072293": "San Diego CA", "USM00072215": "Peachtree City GA"}


def fetch(d):
    import urllib.request
    os.makedirs(d, exist_ok=True)
    out = {}
    for st in NAMES:
        zp = os.path.join(d, st + ".zip")
        if not os.path.exists(zp):
            urllib.request.urlretrieve(f"https://www.ncei.noaa.gov/data/integrated-global-radiosonde-archive/access/data-por/{st}-data.txt.zip", zp)
        res, cur = [], None
        with zipfile.ZipFile(zp) as z, z.open(z.namelist()[0]) as f:
            for raw in io.TextIOWrapper(f, encoding="ascii", errors="replace"):
                if raw[0] == "#":
                    if cur and len(cur["lv"]) >= 20:
                        res.append(cur)
                    y, m, day, h = int(raw[13:17]), int(raw[18:20]), int(raw[21:23]), int(raw[24:26])
                    cur = {"date": f"{y}-{m:02d}-{day:02d}", "hour": h, "lv": []} if 2010 <= y <= 2019 and m in (1, 4, 7, 10) and day in (3, 9, 15, 21, 27) and h in (0, 12) else None
                elif cur is not None:
                    try:
                        p, zz, t = int(raw[9:15]), int(raw[16:21]), int(raw[22:27])
                    except ValueError:
                        continue
                    if p > 0 and zz > -8000 and t > -8000:
                        cur["lv"].append((p, zz, t))
            if cur and len(cur["lv"]) >= 20:
                res.append(cur)
        out[st] = res
        print(st, NAMES[st], len(res), "soundings", file=sys.stderr)
    json.dump(out, open(os.path.join(d, "samples.json"), "w"))


HEIGHTS=[0.5,1,2,3,5,8,11,15,20,25,30]
class Model:
    def __init__(s,kind,site,Tg,ps=None,top=11000.0,hold=0.0):
        s.kind=kind
        if kind=='current': s.a=BowshockAtm(site,Tg)
        elif kind=='const': s.a=HydroAtm(site,Tg)
        else: s.a=HydroAtm(site,Tg,hold=site+hold,top=top)
        s.scale=1.0
        if ps is not None and kind!='current': s.scale=ps/s.a.at(site)[1]
    def rho(s,z):
        T,p,rho=s.a.at(z); return rho*s.scale
def actual(lv,z):
    zs=[l[1] for l in lv]
    if z>zs[-1] or z<zs[0]: return None
    k=bisect.bisect_right(zs,z)
    if k>=len(lv): k=len(lv)-1
    a,b=lv[k-1],lv[k]
    if b[1]==a[1]: return None
    w=(z-a[1])/(b[1]-a[1]); p=math.exp(math.log(a[0])+w*(math.log(b[0])-math.log(a[0]))); T=(a[2]+w*(b[2]-a[2]))/10+273.15
    return p/(R*T)
VARIANTS=[('current (ISA pressure, ISA+dT)',dict(kind='current')),('hydrostatic, ISA+dT at every height',dict(kind='const')),
          ('hydrostatic, dT fades to 0 at 11 km',dict(kind='fade',top=11000.0)),('hydrostatic, dT fades to 0 at 8 km',dict(kind='fade',top=8000.0)),
          ('hydrostatic, dT fades to 0 at 15 km',dict(kind='fade',top=15000.0)),('hydrostatic, dT held 1.5 km then fades to 0 at 11 km',dict(kind='fade',top=11000.0,hold=1500.0)),
          ('hydrostatic, dT fades to 0 at 11 km, site pressure given',dict(kind='fade',top=11000.0,ps=True))]
def run(hours,months=None,stations=None,group=None):
    err={v[0]:collections.defaultdict(list) for v in VARIANTS}; n=0
    for st,snds in S.items():
        if st not in NAMES: continue
        if stations and st not in stations: continue
        for s in snds:
            if s['hour'] not in hours: continue
            if months and int(s['date'][5:7]) not in months: continue
            lv=sorted({(l[0],l[1],l[2]) for l in s['lv']},key=lambda l:l[1])
            if len(lv)<20: continue
            site=float(lv[0][1]); Tg=lv[0][2]/10+273.15; ps=float(lv[0][0])
            dT=Tg-isa(site)[0]
            if group and not group(dT): continue
            n+=1
            for name,kw in VARIANTS:
                kw=dict(kw); 
                if kw.pop('ps',False): kw['ps']=ps
                m=Model(site=site,Tg=Tg,**kw)
                for hk in HEIGHTS:
                    a=actual(lv,site+hk*1000)
                    if a: err[name][hk].append(m.rho(site+hk*1000)/a-1)
    return n,err
def show(title,n,err):
    print(f"\n### {title} ({n} soundings): density error of the model, mean / rms %, by height above the site (km)")
    print('| option | '+' | '.join(str(h) for h in HEIGHTS)+' |'); print('|---|'+'---|'*len(HEIGHTS))
    for name,_ in VARIANTS:
        cells=[]
        for h in HEIGHTS:
            e=err[name][h]
            cells.append('–' if len(e)<5 else f"{100*sum(e)/len(e):+.1f} / {100*math.sqrt(sum(x*x for x in e)/len(e)):.1f}")
        print(f"| {name} | "+' | '.join(cells)+' |')


if __name__ == "__main__":
    a = sys.argv[1:]
    if len(a) == 2 and a[0] == "fetch":
        fetch(a[1])
    elif len(a) == 2 and a[0] == "score":
        S = json.load(open(os.path.join(a[1], "samples.json")))
        show("all stations, 00 UTC (afternoon), ground at least 10 K above ISA", *run([0], group=lambda d: d >= 10))
        show("all stations, 00 UTC, ground within 10 K of ISA", *run([0], group=lambda d: abs(d) < 10))
        show("all stations, 00 UTC, ground at least 10 K below ISA", *run([0], group=lambda d: d <= -10))
        show("all stations, 12 UTC (early morning)", *run([12]))
        show("desert stations (Reno, Las Vegas, Santa Teresa), July, 00 UTC", *run([0], months=[7], stations=["USM00072489", "USM00072388", "USM00072364"]))
        show("Bismarck and Buffalo, January, 00 UTC", *run([0], months=[1], stations=["USM00072764", "USM00072528"]))
    else:
        sys.exit(__doc__)
