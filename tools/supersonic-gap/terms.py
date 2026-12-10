#!/usr/bin/env python3
"""RASAero II's drag by term against Bowshock's on the supersonic flight fixtures.

  terms.py collect <aero-dir>            # RASAero II's exported Aero Plots tables (tools/compare-rasaero/vm/drive.py --aero, the files of
                                         #   tools/flight-comparison/rasaero_aero.py supersonic) -> rasaero-aero-supersonic.csv beside this script:
                                         #   label, Mach 0.3 to 5 in steps of 0.1, Cd power-off and power-on at alpha 0 (sea level)
  terms.py table <workdir> [id ...]      # Markdown: one table per fixture, RASAero II / Bowshock at Mach 1.2 to 4
  terms.py summary <workdir>             # Markdown: one table per Mach number (1.5, 2, 3), the terms down and the fixtures across
  terms.py walk <workdir> <supersonic_gap binary> [id ...]   # the apogee each of RASAero II's terms carries: Bowshock flown on a drag table with one term taken from RASAero II

RASAero II prints no drag by component: a term is the difference of two of its tables (the file, and the file with one thing changed). Its base drag is the power-off less the
power-on Cd of the bare body with a nozzle exit as wide as the base. <workdir> holds Bowshock's side from run.sh (`supersonic_gap sea <id> ...`), at RASAero II's own
condition (sea level) and surface setting, all turbulent. Both programs refer the coefficients to the largest body section (the fin can where there is one).
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from gaplib import *  # noqa: E402,F403

IDS = ["proteus-6", "qu8k", "kinsel-a601", "fmj-balls-005", "fmj-black-rock-6", "kline-rogers-l500", "dont-debate-this", "torrent"]
MACHS=[1.2,1.5,2.0,2.5,3.0,3.5,4.0]
def sea(id,suffix=''):
    rows=list(csv.DictReader(open(os.path.join(WORK,f'{id}-sea{suffix}.csv'))))
    return {round(float(r['mach']),2):{k:float(v) for k,v in r.items()} for r in rows}
def have(l): return l in ras_labels()
def ras_terms(id,M):
    g=lambda s,on=False: Ras(id+s).at(M,on) if have(id+s) else None
    t=g('-t'); noprot=g('-t-noprot'); bare=g('-t-bare'); thin=g('-t-thin')
    fn=(g('-t-barefullnozzle'),g('-t-barefullnozzle',True))
    base=fn[0]-fn[1] if fn[0] is not None else None
    d={'total (as the file)':g(''),'total, all turbulent':t,'power-on credit':(t-g('-t',True)) if t is not None else None,
       'transition (file - all turbulent)':(g('')-t) if t is not None else None,
       'guides':t-noprot if None not in(t,noprot) else None,'fins':noprot-bare if None not in(noprot,bare) else None,
       'fins 0.1 mm thick':thin-bare if None not in(thin,bare) else None,'fin thickness':noprot-thin if None not in(noprot,thin) else None,
       'base':base,'body less base':bare-base if None not in(bare,base) else None,'bare body':bare}
    for k,s in (('nose bluntness','-t-sharp'),('fin LE radius (file)','-t-le0'),('fin can','-t-nocan'),('boat-tail','-t-nobt')):
        d[k]=noprot-g(s) if None not in(noprot,g(s)) else None
    for k,s in (('LE radius 0.02 in added','-t-ler'),('section: double wedge','-t-dw'),('section: square','-t-sq'),('section: rounded','-t-rounded'),('section: biconvex','-t-biconvex'),('bevels twice as long','-t-fx2'),('rough (30 um) - file surface','-t-rough'),('smooth (0) - file surface','-t-smooth')):
        d[k]=g(s)-noprot if None not in(noprot,g(s)) else None
    if None not in (g('-t-bare-rough'),g('-t-bare-smooth')): d['bare body: rough - smooth']=g('-t-bare-rough')-g('-t-bare-smooth')
    return d
def bs_terms(id,M):
    a=sea(id,'-ras')[M]; n=sea(id,'-ras-noprot')[M]; b=sea(id,'-ras-bare')[M]; s=sea(id,'-ras-sharp')[M]; h=sea(id)[M]
    return {'total (headline 20 um)':h['total'],'total, all turbulent':a['total'],'power-on credit':a['total']-a['power_on_total'],'guides':a['prot'],
            'fins':n['fin_friction']+n['fin_le']+n['fin_te']+n['fin_wave'],'fins 0.1 mm thick':n['fin_friction'],'fin thickness':n['fin_le']+n['fin_te']+n['fin_wave'],
            'base':b['base'],'body less base':b['friction']+b['pressure'],'bare body':b['total'],'body friction':b['friction'],'body pressure':b['pressure'],
            'nose bluntness':n['total']-s['total'],'base with fins':n['base']}


def collect(d):
    with open(RAS_TABLES, "w") as out:
        out.write("label,mach,cd_power_off,cd_power_on\n")
        for name in sorted(os.listdir(d)):
            if not name.endswith(".csv"):
                continue
            for r in csv.DictReader(open(os.path.join(d, name))):
                m = round(float(r["Mach"]) * 100)
                if float(r["Alpha"]) == 0 and 30 <= m <= 500 and m % 10 == 0:
                    out.write(f"{name[:-4]},{m / 100:.1f},{float(r['CD Power-Off']):.4f},{float(r['CD Power-On']):.4f}\n")


def table(ids):
    for id in ids:
        if not have(id + "-t-bare"):
            print(f"\n### {id}: RASAero II tables not complete")
            continue
        print(f"\n### {id}\n\n| term (RASAero II / Bowshock) | " + " | ".join(f"M {m}" for m in MACHS) + " |\n|---|" + "---|" * len(MACHS))
        R_ = {m: ras_terms(id, m) for m in MACHS}
        B_ = {m: bs_terms(id, m) for m in MACHS}
        for k in R_[MACHS[0]]:
            if all(R_[m][k] is None for m in MACHS):
                continue
            cells = [f"{R_[m][k]:.3f}" + (f" / {B_[m][k]:.3f}" if B_[m].get(k) is not None else "") for m in MACHS]
            print(f"| {k} | " + " | ".join(cells) + " |")
        for k in ("total (headline 20 um)", "body friction", "body pressure"):
            print(f"| Bowshock only: {k} | " + " | ".join(f"{B_[m][k]:.3f}" for m in MACHS) + " |")


def summary(ids):
    rows = ["total, all turbulent", "bare body", "base", "fins 0.1 mm thick", "fin thickness", "guides", "power-on credit"]
    extra = ["bare body: rough - smooth", "rough (30 um) - file surface", "fin LE radius (file)", "LE radius 0.02 in added", "boat-tail", "transition (file - all turbulent)"]
    ids = [i for i in ids if have(i + "-t-bare")]
    for m in (1.5, 2.0, 3.0):
        print(f"\nMach {m}: RASAero II / Bowshock\n\n| term | " + " | ".join(ids) + " |\n|---|" + "---|" * len(ids))
        R_ = {i: ras_terms(i, m) for i in ids}
        B_ = {i: bs_terms(i, m) for i in ids}
        for k in rows:
            print(f"| {k} | " + " | ".join("–" if R_[i][k] is None else f"{R_[i][k]:.3f} / {B_[i][k]:.3f}" for i in ids) + " |")
        for k in extra:
            print(f"| RASAero II only: {k} | " + " | ".join("–" if R_[i].get(k) is None else f"{R_[i][k]:+.3f}" for i in ids) + " |")
        print("| Bowshock only: headline (20 um) total | " + " | ".join(f"{B_[i]['total (headline 20 um)']:.3f}" for i in ids) + " |")


def walk(binary, ids):
    """Bowshock's flight on a sea-level drag table whose groups are taken from RASAero II one after the other (cumulative)."""
    import subprocess, tempfile, re
    machs = [round(0.3 + 0.1 * i, 1) for i in range(48)]
    def fly(id, rows):
        with tempfile.NamedTemporaryFile("w", suffix=".csv", delete=False) as f:
            f.write("mach,friction,pressure,base,fins,other\n" + "".join(f"{m},{a:.5f},{b:.5f},{c:.5f},{d:.5f},{e:.5f}\n" for m, (a, b, c, d, e) in zip(machs, rows)))
        out = subprocess.run([binary, "fly", id, "--ras", "--table", f.name], capture_output=True, text=True).stdout
        os.unlink(f.name)
        m = re.search(r"apogee ([0-9.]+) ft .*peak speed ([0-9.]+) ft/s.*time to apogee ([0-9.]+) s", out)
        return tuple(float(x) for x in m.groups()) if m else (float("nan"),) * 3
    print("| fixture | Bowshock on its own table: apogee ft | + RASAero II's guides | + its fins | + its bare body (all of its power-off table) | RASAero II's own flight (its file): apogee ft, peak ft/s, s | guides % | fins % | body % |")
    print("|---|---|---|---|---|---|---|---|---|")
    for id in ids:
        if not have(id + "-t-bare"):
            continue
        b = sea(id, "-ras")
        own = [(b[m]["friction"], b[m]["pressure"], b[m]["base"], b[m]["fin_friction"] + b[m]["fin_le"] + b[m]["fin_te"] + b[m]["fin_wave"], b[m]["prot"]) for m in machs]
        r = {m: ras_terms(id, m) for m in machs}
        steps = [own]
        steps.append([(a, p, c, f, r[m]["guides"]) for m, (a, p, c, f, o) in zip(machs, own)])
        steps.append([(a, p, c, r[m]["fins"], r[m]["guides"]) for m, (a, p, c, f, o) in zip(machs, own)])
        steps.append([(r[m]["bare body"] - c, 0.0, c, r[m]["fins"], r[m]["guides"]) for m, (a, p, c, f, o) in zip(machs, own)])
        ap = [fly(id, s) for s in steps]
        pct = lambda i: f"{100 * (ap[i - 1][0] - ap[i][0]) / ap[-1][0]:+.1f}"
        print(f"| {id} | {ap[0][0]:.0f} | {ap[1][0]:.0f} | {ap[2][0]:.0f} | {ap[3][0]:.0f} ({ap[3][1]:.0f} ft/s, {ap[3][2]:.1f} s) | {RAS_FLIGHT.get(id, '–')} | {pct(1)} | {pct(2)} | {pct(3)} |")


# RASAero II's own flight of each example file (the numbers stored in the file: MaxAltitude ft, MaxVelocity ft/s, TimetoApogee s)
RAS_FLIGHT = {"proteus-6": "81499, 3063, 68.7", "qu8k": "119684, 3753, 85.9", "kinsel-a601": "41098, 2089, 49.1", "fmj-balls-005": "38772, 2567, 45.1",
              "fmj-black-rock-6": "32548, 2744, 40.4", "kline-rogers-l500": "26509, 2229, 34.1", "dont-debate-this": "61982, 3469, 55.5", "torrent": "13717, 1404, 27.1"}

if __name__ == "__main__":
    a = sys.argv[1:]
    if len(a) == 2 and a[0] == "collect":
        collect(a[1])
    elif len(a) >= 2 and a[0] == "table":
        WORK = a[1]
        table(a[2:] or IDS)
    elif len(a) >= 2 and a[0] == "summary":
        WORK = a[1]
        summary(a[2:] or IDS)
    elif len(a) >= 3 and a[0] == "walk":
        WORK = a[1]
        walk(a[2], a[3:] or IDS)
    else:
        sys.exit(__doc__)
