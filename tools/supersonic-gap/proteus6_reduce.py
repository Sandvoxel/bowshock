#!/usr/bin/env python3
"""Proteus 6 (Curt Newport and Jeff Taylor, Loki P9381): the coast drag in the published velocity traces of its two accelerometers.

  proteus6_reduce.py <workdir> [--write-registry DATA.CSV]
  proteus6_reduce.py digitise <fc-Proteus6_5.jpg>      # the two traces again from the plot (needs numpy and Pillow); writes data/proteus6-velocity-accel{1,2}.csv

The traces are the yellow and cyan curves of the velocity plot of https://www.rasaero.com/comp-flight-Proteus6.htm (velocity "based on accel data", one curve per ARTS
package, 0 to 50 s), digitised into data/proteus6-velocity-accel{1,2}.csv. <workdir> holds Bowshock's side from run.sh (proteus-6-grid.csv, proteus-6-grid-noprot.csv,
proteus-6-traj.csv). Facts used (RASAero II's example file and motor entry, transcribed in the fixture): launch weight 186.7 lb, 34.641 kg of propellant, 6 in body,
site 3933 ft and 80 F. The day's air is not published: the model's atmosphere at the fixture's site is used and the Reno radiosondes of another Black Rock day shown beside it.
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from gaplib import *  # noqa: E402,F403

HERE = os.path.dirname(os.path.abspath(__file__))
FT = 0.3048
SITE, TG = 3933 * FT, (80 - 32) / 1.8 + 273.15
MASS = 186.7 * 0.45359237 - 34.641  # after burnout, kg
AREF = math.pi * (6 * 0.0254) ** 2 / 4
WINDOWS = [(8.0, 9.0), (8.5, 9.5), (9, 10), (9.5, 10.5), (10, 12), (11, 13), (12, 14), (13, 15), (14, 16), (15, 18), (17, 20), (19, 22), (21, 25), (24, 28), (27, 32)]


def digitise(image):
    import numpy as np
    from PIL import Image

    im = np.asarray(Image.open(image).convert("RGB")).astype(int)
    r, g, b = im[..., 0], im[..., 1], im[..., 2]
    x0, x1, y0, y1 = 141, 635, 27, 369  # the plot area; grid lines every 10 s (99 px) and 500 ft/s (49.3 px), the 3000 ft/s line at row 75

    def track(mask):
        out, prev = [], None
        for x in range(x0 + 1, x1):
            ys = np.where(mask[y0 : y1 + 2, x])[0] + y0
            if len(ys) == 0:
                continue
            clusters, cur = [], [ys[0]]
            for y in ys[1:]:
                if y - cur[-1] <= 1:
                    cur.append(y)
                else:
                    clusters.append(cur)
                    cur = [y]
            clusters.append(cur)
            best = max(clusters, key=lambda c: np.mean(c)) if prev is None else min(clusters, key=lambda c: abs(np.mean(c) - prev))
            if prev is not None and abs(np.mean(best) - prev) > 14:
                continue
            prev = float(np.mean(best))
            out.append(((x - 141.0) / 9.9, (370.8 - prev) / 49.3 * 500.0))
        return out

    for name, mask in (("accel1", (r > 180) & (g > 180) & (b < 150)), ("accel2", (r < 150) & (g > 180) & (b > 180))):
        path = os.path.join(HERE, "data", f"proteus6-velocity-{name}.csv")
        head = [l for l in open(path) if l.startswith("#")] if os.path.exists(path) else []
        with open(path, "w") as f:
            f.write("".join(head) + "t_s,v_fps\n" + "".join(f"{t:.2f},{v:.0f}\n" for t, v in track(mask)))
        print("wrote", path)


def trace(name):
    """(t s, v m/s, h m): the digitised speed, and the height by integrating it (as the source did: straight up)."""
    pts = [l.split(",") for l in open(os.path.join(HERE, "data", f"proteus6-velocity-{name}.csv")) if l[0] not in "#t"]
    pts = [(float(a), float(b) * FT) for a, b in pts]
    h, out, prev = 0.0, [], pts[0]
    for p in pts[1:]:
        h += 0.5 * (p[1] + prev[1]) * (p[0] - prev[0])
        out.append((p[0], p[1], h))
        prev = p
    return out


def slope(s, t0, t1):
    w = [(t, v) for t, v, h in s if t0 <= t <= t1]
    n = len(w)
    mt, mv = sum(t for t, v in w) / n, sum(v for t, v in w) / n
    return sum((t - mt) * (v - mv) for t, v in w) / sum((t - mt) ** 2 for t, v in w), mv, [h for t, v, h in s if t >= 0.5 * (t0 + t1)][0]


def report(write):
    s1, s2 = trace("accel1"), trace("accel2")
    g, gn = Grid(os.path.join(WORK, "proteus-6-grid.csv")), Grid(os.path.join(WORK, "proteus-6-grid-noprot.csv"))
    ras = Ras("proteus-6") if "proteus-6" in ras_labels() else None
    model = HydroAtm(SITE, TG, top=11000.0)
    print("## The boost\n")
    p1, p2 = max(s1, key=lambda x: x[1]), max(s2, key=lambda x: x[1])
    print(f"Peak speed: accelerometer 1 {p1[1] / FT:.0f} ft/s at {p1[0]:.2f} s and {p1[2] / FT:.0f} ft, accelerometer 2 {p2[1] / FT:.0f} ft/s at {p2[0]:.2f} s and {p2[2] / FT:.0f} ft ")
    print("(published: 3201 ft/s, the mean of the two).", end=" ")
    traj = [r for r in csv.DictReader(open(os.path.join(WORK, "proteus-6-traj.csv")))]
    pk = max(traj, key=lambda r: float(r["air_speed"]))
    print(f"Bowshock, on RASAero II's motor entry: {float(pk['air_speed']) / FT:.0f} ft/s at {float(pk['t']):.2f} s and {float(pk['altitude_m']) / FT:.0f} ft.\n")
    print("| s | accelerometer 1 ft/s | accelerometer 2 | Bowshock |\n|---|---|---|---|")
    at = lambda s, t: [x for x in s if x[0] >= t][0][1] / FT
    for t in (0.5, 1, 2, 3, 4, 5, 6, 6.5, 7, 8, 10):
        b = min(traj, key=lambda r: abs(float(r["t"]) - t))
        print(f"| {t} | {at(s1, t):.0f} | {at(s2, t):.0f} | {float(b['air_speed']) / FT:.0f} |")
    print("\n## Coast drag\n")
    print(f"Cd = m (-dv/dt - g) / (q A): the slope of each trace over the window, burnout mass {MASS:.2f} kg, the 6 in body's area, the height by integrating the trace.\n")
    rows = []
    for an, atm in (("atmosphere.rs now (hydrostatic), the fixture's site", model), ("the Reno radiosondes of 30 Sep 2011 (another Black Rock day)", SoundingAtm()), ("atmosphere.rs before", BowshockAtm(SITE, TG))):
        print(f"\nAir: {an}.\n")
        print("| s | Mach | Re/m | Cd accelerometer 1 | 2 | mean | Bowshock 20 um | Bowshock, no guides | RASAero II (sea-level table) | measured / Bowshock | / RASAero II |\n|---|---|---|---|---|---|---|---|---|---|---|")
        for t0, t1 in WINDOWS:
            cds, ms = [], []
            for s in (s1, s2):
                dv, v, h = slope(s, t0, t1)
                Tk, p, rho = atm.at(SITE + h)
                cds.append(MASS * (-dv - G0 * (RE / (RE + SITE + h)) ** 2) / (0.5 * rho * v * v * AREF))
                ms.append((v / math.sqrt(1.4 * R * Tk), rho * v / visc(Tk)))
            mach, re, cd = (ms[0][0] + ms[1][0]) / 2, (ms[0][1] + ms[1][1]) / 2, (cds[0] + cds[1]) / 2
            b = g.at(mach, re)
            rr = ras.at(mach) if ras else float("nan")
            print(f"| {t0}-{t1} | {mach:.2f} | {re:.2e} | {cds[0]:.3f} | {cds[1]:.3f} | {cd:.3f} | {b:.3f} | {gn.at(mach, re):.3f} | {rr:.3f} | {cd / b:.2f} | {cd / rr:.2f} |")
            if atm is model and t0 in (8.0, 9, 10, 12, 14, 17, 21, 27):
                # uncertainty: 3 % mass, 4 % density (the day's air is not published), 4 % slope of a digitised curve, and half the difference of the two instruments
                rows.append((mach, cd, math.hypot(cd * 0.064, 0.5 * abs(cds[0] - cds[1])), re, t0, t1))
    if write:
        with open(write, "w") as f:
            f.write("# proteus-6-coast: power-off (coast) drag coefficient of Proteus 6 from the published velocity traces of its two accelerometers; written by tools/supersonic-gap/proteus6_reduce.py; see source.md.\n")
            f.write("quantity,mach,alpha_deg,value,uncertainty,reynolds,notes\n")
            for mach, cd, unc, re, t0, t1 in rows:
                f.write(f"CD0,{mach:.2f},0,{cd:.4f},{unc:.4f},{re:.3g},kind=flight_coast; mean of the two ARTS accelerometers, {t0:g} to {t1:g} s after launch: Cd = m (-dv/dt - g) / (q A) from the slope of each digitised velocity trace, burnout mass 50.04 kg, the 6 in body's area, height by integrating the trace, air of the model's hydrostatic atmosphere at 3933 ft and 80 F (the day's sounding is not published); total drag WITH the base, motor burnt out; uncertainty = 6.4 % (mass 3, density 4, slope 4) and half the difference of the two instruments in quadrature\n")
        print(f"\nwrote {write}")
    print("\n### Coast from the traces' state at 8.0 s, straight up\n")
    print("Apogee ft above the pad. Published: 85 067 ft, the mean of the two accelerometers (about 88 000 and 82 000 on the page's altitude plot).\n")
    print("| air | trace | ft/s, ft at 8 s | Bowshock 20 um | Bowshock, no guides | Bowshock x 1.3 | RASAero II table |\n|---|---|---|---|---|---|---|")
    for an, atm in (("atmosphere.rs now", model), ("Reno, 30 Sep 2011", SoundingAtm()), ("atmosphere.rs before", BowshockAtm(SITE, TG))):
        for name, s in (("accelerometer 1", s1), ("accelerometer 2", s2)):
            t, v, h = [x for x in s if x[0] >= 8.0][0]
            fs = [lambda m, re: g.at(m, re), lambda m, re: gn.at(m, re), lambda m, re: 1.3 * g.at(m, re)] + ([lambda m, re: ras.at(m)] if ras else [])
            print(f"| {an} | {name} | {v / FT:.0f}, {h / FT:.0f} | " + " | ".join(f"{coast(h, v, MASS, AREF, SITE, atm, f)[0] / FT:.0f}" for f in fs) + " |")
    print("\nSpeed ft/s along the coast from accelerometer 1's state at 8 s (atmosphere.rs now):\n\n| s | trace | Bowshock | Bowshock x 1.3 | RASAero II |\n|---|---|---|---|---|")
    t, v, h = [x for x in s1 if x[0] >= 8.0][0]
    tr = []
    for f in (lambda m, re: g.at(m, re), lambda m, re: 1.3 * g.at(m, re), (lambda m, re: ras.at(m)) if ras else (lambda m, re: float("nan"))):
        tr.append([])
        coast(h, v, MASS, AREF, SITE, model, f, trace=tr[-1], t0=t)
    for tt in (10, 12, 15, 20, 25, 30, 40, 49):
        near = lambda x: min(x, key=lambda y: abs(y[0] - tt))[1] / FT if x else float("nan")
        print(f"| {tt} | {at(s1, tt):.0f} | " + " | ".join(f"{near(x):.0f}" for x in tr) + " |")


if __name__ == "__main__":
    a = sys.argv[1:]
    if len(a) == 2 and a[0] == "digitise":
        digitise(a[1])
    elif a and not a[0].startswith("-"):
        WORK = a[0]
        report(a[a.index("--write-registry") + 1] if "--write-registry" in a else None)
    else:
        sys.exit(__doc__)
