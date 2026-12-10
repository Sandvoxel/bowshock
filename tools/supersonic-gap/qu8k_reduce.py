#!/usr/bin/env python3
"""Qu8k (Derek Deville, Black Rock, 30 Sep 2011): what the flight's own accelerometer record says about its thrust and its coast drag.

  qu8k_reduce.py <workdir> [--write-eng FILE] [--write-registry DATA.CSV]

<workdir> holds Bowshock's side, made by run.sh (`supersonic_gap grid qu8k --noprot` and `--guides 1.021,1.021` -> qu8k-grid-noprot.csv, qu8k-grid-guides.csv; `supersonic_gap fly qu8k --noprot --traj`
-> qu8k-noprot-traj.csv, whose power-on Cd is the drag of the thrust reduction). The record is data/qu8k-rdas.csv (the builder's R-DAS file, 200 Hz axial acceleration in g,
1 g on the pad), the air the Reno radiosondes of the day (data/reno-2011-09-30.json). Printed: the offset of the record, the apogee its integration gives, the thrust it
implies against RASAero II's motor entry, the coast Cd against Bowshock and RASAero II, and the coast from the record's state after burnout.

Facts used (the builder's flight report, https://www.ddeville.com/copy-of-black-dragon): launch weight 314.5 lb (RASAero II's file; the report's page says 320 lb), 153 lb of
propellant, 6 in nozzle exit, launched from a tower without lugs or rail guides, fin can 8.375 in (the reference area here, as in the fixture).
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from gaplib import *  # noqa: E402,F403

HERE = os.path.dirname(os.path.abspath(__file__))
FT, LB = 0.3048, 0.45359237
SITE = 1191.0  # the playa, m above sea level
M0, MP = 314.5 * LB, 153 * LB
MASS = M0 - MP  # after burnout, kg
AREF = math.pi * (8.375 * 0.0254) ** 2 / 4
AE = math.pi * (6 * 0.0254) ** 2 / 4
OFFSET = 0.08  # g, see `offset()`


def record():
    rows = [l.split(",") for l in open(os.path.join(HERE, "data", "qu8k-rdas.csv")) if l[0] not in "#t"]
    return [float(r[0]) for r in rows], [float(r[1]) for r in rows]


T, F = record()
ATM = SoundingAtm()


def integrate(offset):
    """The record integrated straight up: rows (t, specific force g, v m/s, h m, Mach, q Pa, density, temperature)."""
    v = h = 0.0
    out = []
    for i in range(1, len(T)):
        if T[i] < 0:
            continue
        dt = T[i] - T[i - 1]
        g = G0 * (RE / (RE + SITE + h)) ** 2
        v += ((0.5 * (F[i] + F[i - 1]) - offset) * G0 - g) * dt
        h += v * dt
        Tk, p, rho = ATM.at(SITE + h)
        out.append((T[i], F[i] - offset, v, h, v / math.sqrt(1.4 * R * Tk), 0.5 * rho * v * v, rho, Tk))
    return out


def offset():
    print("## The record's offset\n")
    print("Mean reading in the late coast, where the drag is below 0.01 g (it should read zero to minus 0.01 g), and on the pad (it should read 1.0 g):\n")
    print("| seconds | mean reading g | drag there, g (Bowshock's Cd) | offset g |\n|---|---|---|---|")
    o = integrate(OFFSET)
    grid = Grid(os.path.join(WORK, "qu8k-grid-noprot.csv"))
    for a, b in ((40, 50), (50, 60), (60, 70), (70, 80), (80, 85)):
        s = [x for tt, x in zip(T, F) if a <= tt < b]
        w = [x for x in o if a <= x[0] < b]
        drag = sum(x[5] * AREF * grid.at(x[4], x[6] * x[2] / visc(x[7])) / (MASS * G0) for x in w) / len(w)
        print(f"| {a}-{b} | {sum(s) / len(s):+.3f} | {drag:.3f} | {sum(s) / len(s) + drag:+.3f} |")
    print(f"\nOn the pad (the 3 samples before first motion): {', '.join(str(x) for tt, x in zip(T, F) if tt < -0.025)} g. Offset removed below: {OFFSET} g.\n")
    print("| offset removed g | peak speed ft/s (Mach) | at s, ft | apogee ft | at s |\n|---|---|---|---|---|")
    for b in (0.0, 0.06, 0.08, 0.10):
        o = integrate(b)
        pk, ap = max(o, key=lambda r: r[2]), max(o, key=lambda r: r[3])
        print(f"| {b:.2f} | {pk[2] / FT:.0f} ({pk[4]:.2f}) | {pk[0]:.2f}, {pk[3] / FT:.0f} | {ap[3] / FT:.0f} | {ap[0]:.1f} |")


def thrust(offset=OFFSET, tend=12.0):
    """Thrust from the record: F = m a + D, the mass by the impulse delivered, D from Bowshock's power-on Cd. Rows (t, F N, F sea-level equivalent, m, v, h, Mach, D)."""
    rows = [r for r in csv.DictReader(open(os.path.join(WORK, "qu8k-noprot-traj.csv"))) if float(r["thrust"]) > 0 and float(r["mach"]) > 0.05]
    cdt = [(float(r["mach"]), float(r["cd"])) for r in rows]
    xs = [a for a, _ in cdt]

    def cd_on(m):
        i = min(max(bisect.bisect_right(xs, m) - 1, 0), len(cdt) - 2)
        w = min(max((m - cdt[i][0]) / (cdt[i + 1][0] - cdt[i][0]), 0), 1)
        return cdt[i][1] + w * (cdt[i + 1][1] - cdt[i][1])

    tot = None
    for _ in range(6):
        v = h = imp = 0.0
        out = []
        for i in range(1, len(T)):
            if T[i] <= 0:
                continue
            if T[i] > tend:
                break
            dt = T[i] - T[i - 1]
            fm = 0.5 * (F[i] + F[i - 1]) - offset
            m = M0 - (MP * imp / tot if tot else MP * min(T[i] / 10.5, 1))
            Tk, p, rho = ATM.at(SITE + h)
            mach = v / math.sqrt(1.4 * R * Tk)
            drag = 0.5 * rho * v * v * AREF * cd_on(max(mach, 0.06))
            thrust_now = max(m * fm * G0 + drag, 0.0)
            imp += thrust_now * dt
            v += (fm * G0 - G0 * (RE / (RE + SITE + h)) ** 2) * dt
            h += v * dt
            out.append((T[i], thrust_now, thrust_now - (101325.0 - p) * AE, m, v, h, mach, drag))
        tot = imp
    return out, tot


def eng_points(o):
    pts, t0 = [], 0.0
    while t0 < 11.99:
        dt = 0.125 if t0 < 0.5 else 0.25
        w = [x for x in o if t0 < x[0] <= t0 + dt]
        pts.append((t0 + dt / 2, max(sum(x[2] for x in w) / len(w), 0.0)))
        t0 += dt
    mean = sum(p[1] for p in pts) / len(pts)
    last = max(i for i, p in enumerate(pts) if p[1] > 0.01 * mean)
    return pts[: last + 1] + [(pts[last][0] + 0.25, 0.0)]


def thrust_report(write):
    print("\n## The thrust the record implies\n")
    o, tot = thrust()
    pts = eng_points(o)
    sea = sum((b[0] - a[0]) * (a[1] + b[1]) / 2 for a, b in zip([(0, 0)] + pts, pts))
    print(f"Impulse as flown {tot / 1000:.1f} kN s over {pts[-1][0]:.1f} s (delivered specific impulse {tot / (MP * G0):.0f} s on 153 lb of propellant); sea-level equivalent {sea / 1000:.1f} kN s; ")
    print(f"the drag of the reduction is {sum(x[7] * 0.005 for x in o) / 1000:.1f} kN s of it (Bowshock's power-on Cd). RASAero II's `Q18000` entry (a BurnSim export): 144.3 kN s in 10.0 s at sea level.\n")
    print("| s | record g | thrust as flown N | mass kg |\n|---|---|---|---|")
    for t0 in (0.5, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 10.5, 11):
        w = [x for x in o if t0 - 0.125 < x[0] <= t0 + 0.125]
        f = [x for tt, x in zip(T, F) if t0 - 0.125 < tt <= t0 + 0.125]
        print(f"| {t0} | {sum(f) / len(f) - OFFSET:.2f} | {sum(x[1] for x in w) / len(w):.0f} | {sum(x[3] for x in w) / len(w):.1f} |")
    if write:
        keep = [l.rstrip("\n") for l in open(write) if l.startswith(";")] if os.path.exists(write) else ["; Qu8k: thrust reduced from the flight's accelerometer record (tools/supersonic-gap/qu8k_reduce.py)"]
        keep = [l for l in keep if l != ";"]
        with open(write, "w") as f:
            f.write("\n".join(keep) + f"\nQ13000-flight 203 2438 0 {MP:.3f} {115.696 - (72.515 - MP):.3f} Deville\n")
            f.write("".join(f"   {tt:.3f} {ff:.1f}\n" for tt, ff in pts) + ";\n")
        print(f"\nwrote {write}")


def coast_table(offset):
    """Coast Cd by time window after the thrust ends: (t, Mach, v, h, q, specific force, Cd, Re per metre)."""
    o = integrate(offset)
    res, tt = [], 13.5
    while tt < 60:
        w = [r for r in o if tt <= r[0] < tt + (0.5 if tt < 20.5 else 1.0 if tt < 30.5 else 2.0)]
        if not w:
            break
        n = len(w)
        fm, q, mach, h, v, rho, Tk = (sum(r[k] for r in w) / n for k in (1, 5, 4, 3, 2, 6, 7))
        res.append((w[0][0], mach, v, h, q, fm, -fm * G0 * MASS / (q * AREF), rho * v / visc(Tk)))
        tt = w[-1][0] + 0.0049
    return res


def coast_report(write):
    print("\n## Coast drag\n")
    g, gn = Grid(os.path.join(WORK, "qu8k-grid-guides.csv")), Grid(os.path.join(WORK, "qu8k-grid-noprot.csv"))
    labels = ras_labels()
    ras, rasn = (Ras(l) if l in labels else None for l in ("qu8k", "qu8k-t-noprot"))
    b, lo, hi, raw = coast_table(OFFSET), coast_table(OFFSET - 0.02), coast_table(OFFSET + 0.02), coast_table(0.0)
    print(f"Cd = -m a / (q A): burnout mass {MASS:.2f} kg, A of the 8.375 in fin can, air of the day's radiosondes. Bowshock at the flight's Reynolds number; RASAero II's table is at sea level.\n")
    print("| s | Mach | Re/m | measured, 0.08 g removed (0.06 .. 0.10) | as recorded | Bowshock, no guides | Bowshock, the file's guides | RASAero II, its file | RASAero II, no guides | measured / Bowshock no guides |")
    print("|---|---|---|---|---|---|---|---|---|---|")
    rows = []
    for y, l, h, x in zip(b, lo, hi, raw):
        mach, re = y[1], y[7]
        if mach < 1.5:
            break
        f = lambda r: f"{r.at(mach):.3f}" if r else "–"
        print(f"| {y[0]:.1f} | {mach:.2f} | {re:.2e} | {y[6]:.3f} ({l[6]:.3f} .. {h[6]:.3f}) | {x[6]:.3f} | {gn.at(mach, re):.3f} | {g.at(mach, re):.3f} | {f(ras)} | {f(rasn)} | {y[6] / gn.at(mach, re):.2f} |")
        # uncertainty: 3 % mass, 2 % density, 2 % accelerometer scale, 1 % speed twice, and 0.02 g of offset
        unc = y[6] * math.hypot(0.047, 0.02 / abs(y[5]))
        rows.append((mach, y[6], unc, re, y[0], y[5]))
    if write:
        with open(write, "w") as f:
            f.write("# qu8k-deville-2011-coast: power-off (coast) drag coefficient of Qu8k from the flight's own accelerometer record; written by tools/supersonic-gap/qu8k_reduce.py; see source.md.\n")
            f.write("quantity,mach,alpha_deg,value,uncertainty,reynolds,notes\n")
            # one row per 0.1 of Mach (the 0.5 s windows overlap in what they say)
            keep = [min(rows, key=lambda r: abs(r[0] - 0.1 * k)) for k in range(15, 29)]
            for mach, cd, unc, re, t0, fm in sorted(set(keep), reverse=True):
                use = "" if mach >= 1.995 else " use=reference;"
                f.write(f"CD0,{mach:.2f},0,{cd:.4f},{unc:.4f},{re:.3g},kind=flight_coast;{use} R-DAS axial accelerometer {t0:.1f} s after launch, mean specific force {fm:+.3f} g after removing the 0.08 g offset; Cd = -m a / (q A) with the burnout mass 73.25 kg, the 8.375 in fin-can area, speed and height by integrating the record, air from the Reno radiosondes of 30 Sep 12Z and 1 Oct 00Z 2011; total drag WITH the base, motor burnt out; uncertainty = 4.7 % (mass 3, density 2, accelerometer scale 2, speed 1 twice) and 0.02 g of offset in quadrature\n")
        print(f"\nwrote {write}")
    print("\n### Coast from the record's state at 13.5 s (thrust over), straight up\n")
    print("| offset removed g | the record: ft/s and ft at 13.5 s; apogee ft; s | air | Bowshock, no guides | Bowshock, the file's guides | RASAero II, its file |\n|---|---|---|---|---|---|")
    tg, site_fix = (80 - 32) / 1.8 + 273.15, 3750 * FT
    for off in (OFFSET, 0.0):
        o = integrate(off)
        st, apo = [x for x in o if x[0] >= 13.5][0], max(o, key=lambda r: r[3])
        for an, atm in (("radiosondes of the day", ATM), ("atmosphere.rs now, the fixture's site", HydroAtm(site_fix, tg, top=11000.0)), ("atmosphere.rs before", BowshockAtm(site_fix, tg))):
            cells = []
            for cd in (lambda m, re: gn.at(m, re), lambda m, re: g.at(m, re), (lambda m, re: ras.at(m)) if ras else None):
                if cd is None:
                    cells.append("–")
                    continue
                h, t = coast(st[3], st[2], MASS, AREF, SITE, atm, cd)
                cells.append(f"{h / FT:.0f} ({100 * (h / apo[3] - 1):+.1f} %), {13.5 + t:.1f} s")
            print(f"| {off:.2f} | {st[2] / FT:.0f}, {st[3] / FT:.0f}; {apo[3] / FT:.0f}; {apo[0]:.1f} | {an} | " + " | ".join(cells) + " |")


if __name__ == "__main__":
    args = sys.argv[1:]
    if not args or args[0].startswith("-"):
        sys.exit(__doc__)
    WORK = args[0]
    opt = lambda name: args[args.index(name) + 1] if name in args else None
    offset()
    thrust_report(opt("--write-eng"))
    coast_report(opt("--write-registry"))
