#!/usr/bin/env python3
"""The coast of each program from the LOGGED state half a second after burnout: which program's coast drag reaches the logged apogee.

  LFL_LOGS=<log-dir> LFL_REF=<workdir>/ref GAP_DUMP=<dump-dir> python3 coast_from_state.py > coast_from_state.md

A point mass in the vertical plane, dV/dt = -Cd rho V^2 A/(2 m) - g sin(gamma), d gamma/dt = -g cos(gamma)/V, dh/dt = V sin(gamma), started from the logged height,
speed and flight-path angle and flown with each program's Cd(Mach) at the mass that program flew, in the atmosphere of coast_<id>.md (pad pressure and temperature,
6.5 K/km). So the boost, where the three programs share the motor file and the mass, is out of it. Inputs:
  * OpenRocket: its static Cd of the harness output (LFL_REF), its own finishes and burnout mass;
  * RASAero II: its sea-level tables of ../rasaero-aero.csv (30.5 and 10.2 um), the scorecard's mass;
  * Bowshock: the coast Cd of its own flights by Mach bin, written by `GAP_DUMP=<dump-dir> flight_comparison gap ...` (the .ork's finishes at OpenRocket's mass,
    30.5 um and the 20 um headline at the scorecard's mass).
Hyperion-II: Blue Raven inertial velocity vector and height. Prometheus: TeleMetrum vertical speed; its start height is the barometric apogee less the integral of
that speed (the barometer lags in the boost), its path 6 degrees off the vertical (the rail). A second table flies every program's drag at one mass: the
scorecard's (Prometheus: the sourced one) and, for Hyperion, whose flown mass is unknown, 17 % and 21 % more (illustrations, not estimates). Check of the method: from Bowshock's own state at the same time, with
its own Cd, the point mass reaches 0.7 % and 0.9 % less than Bowshock's own apogee.
"""
import csv
import json
import os
import sys

import numpy as np

from coastlib import FT, Atm, f2k, gloc, log_path, ref_path

HERE = os.path.dirname(os.path.abspath(__file__))
DUMP = os.environ.get("GAP_DUMP") or sys.exit("GAP_DUMP is not set: the directory `GAP_DUMP=<dir> flight_comparison gap ...` wrote")


def table(mach, cd):
    mach, cd = np.array(mach), np.array(cd)
    ok = np.isfinite(cd)
    return lambda x: np.interp(x, mach[ok], cd[ok])


def programs(fid, stem, simname):
    d = json.load(open(ref_path(stem)))
    sim = [x for x in d["simulations"] if x["name"] == simname and x["variant"] == "stored"][0]
    cfg = [c for c in d["configs"] if c["id"] == sim["config"]][0]
    a = [r for r in cfg["aero"] if r["alpha_deg"] == 0.0]
    ras = {}
    for r in csv.DictReader(open(os.path.join(HERE, "..", "rasaero-aero.csv"))):
        ras.setdefault(r["label"], []).append((float(r["mach"]), float(r["cd_power_off"])))
    lines = open(os.path.join(DUMP, fid + ".tsv")).read().splitlines()
    mass = dict(zip(["or", "file", "head"], [float(x) for x in lines[0].split()[5::2]]))
    t = np.array([[float(x) for x in line.split("\t")] for line in lines[2:]])
    return [
        ("OpenRocket (file finishes)", table([r["mach"] for r in a], [r["cd"] for r in a]), mass["or"]),
        ("RASAero II 30.5 um", table(*zip(*ras[fid])), mass["head"]),
        ("RASAero II 10.2 um", table(*zip(*ras[fid + "_smoother"])), mass["head"]),
        ("Bowshock file finishes", table(t[:, 0], t[:, 1]), mass["file"]),
        ("Bowshock 30.5 um", table(t[:, 0], t[:, 2]), mass["head"]),
        ("Bowshock 20 um (headline)", table(t[:, 0], t[:, 3]), mass["head"]),
    ], cfg["reference_area"]


def coast(h, v, sin_gamma, atm, site_alt, cd, mass, aref, k=1.0, dt=0.005):
    g = np.arcsin(min(1.0, sin_gamma))
    while v * np.sin(g) > 0:
        gravity = gloc(site_alt + h)
        drag = k * cd(v / atm.a(h)) * atm.rho(h) * v * v * aref / (2 * mass)
        v += (-drag - gravity * np.sin(g)) * dt
        g += (-gravity * np.cos(g) / max(v, 1e-6)) * dt
        h += v * np.sin(g) * dt
    return h


def report(name, fid, stem, simname, h0, v0, sin0, atm, site_alt, apogee, t0, note, heavier=()):
    progs, aref = programs(fid, stem, simname)
    print(f"\n### {name}\n\n{note} State at {t0:.1f} s: {h0:.0f} m above the pad, {v0:.1f} m/s, {np.degrees(np.arcsin(min(1, sin0))):.1f} deg above the horizon; logged apogee {apogee:.0f} m ({apogee / FT:.0f} ft).\n")
    print("| drag used for the coast | mass kg | apogee m | against the logged apogee | Cd factor that reaches it |")
    print("|---|---|---|---|---|")
    for pname, cd, mass in progs:
        h = coast(h0, v0, sin0, atm, site_alt, cd, mass, aref)
        lo, hi = 0.3, 2.5
        for _ in range(40):
            mid = 0.5 * (lo + hi)
            if coast(h0, v0, sin0, atm, site_alt, cd, mass, aref, mid) > apogee:
                lo = mid
            else:
                hi = mid
        print(f"| {pname} | {mass:.2f} | {h:.0f} | {100 * (h - apogee) / apogee:+.1f} % | {0.5 * (lo + hi):.2f} |")
    h = coast(h0, v0, sin0, atm, site_alt, lambda m: 0.0, 1.0, aref)
    print(f"| no drag | | {h:.0f} | {100 * (h - apogee) / apogee:+.1f} % | |")
    # the coast measures CdA/m: every program's drag at one mass, the scorecard's and (where the flown mass is unknown) heavier ones
    head = progs[-1][2]
    print("\nEvery program's drag at one mass, apogee against the logged one:\n")
    print("| mass after burnout | " + " | ".join(p[0] for p in progs) + " |")
    print("|---|" + "---|" * len(progs))
    for factor in (1.0, *heavier):
        label = f"{head * factor:.2f} kg" + (" (the scorecard's)" if factor == 1.0 else f" (+{100 * (factor - 1):.0f} %)")
        print(f"| {label} | " + " | ".join(f"{100 * (coast(h0, v0, sin0, atm, site_alt, cd, head * factor, aref) - apogee) / apogee:+.1f} %" for _, cd, _ in progs) + " |")
    for kind in ("file", "head"):
        tr = np.loadtxt(os.path.join(DUMP, f"{fid}.{kind}.traj.tsv"), skiprows=1)
        i = np.argmin(abs(tr[:, 0] - t0))
        print(f"\nBowshock's own flight ({'the .ork finishes and mass' if kind == 'file' else 'headline'}) at {t0:.1f} s: {tr[i, 1]:.0f} m, {tr[i, 2]:.1f} m/s ({100 * (tr[i, 2] / v0 - 1):+.1f} % against the log).", end="")
    print()


# Hyperion-II: Blue Raven
r = list(csv.reader(open(log_path("hyp_br.csv"))))
ix = {n.strip(): i for i, n in enumerate(r[0])}
col = lambda n: np.array([float(line[ix[n]]) for line in r[1:]])
t, up, ia = col("Flight_Time_(s)"), col("Velocity_Up") * FT, col("Inertial_Altitude") * FT
v = np.sqrt(up**2 + (col("Velocity_DR") * FT) ** 2 + (col("Velocity_CR") * FT) ** 2)
i = np.argmin(abs(t - 3.5))
report("Hyperion-II", "hyperion-ii", "hyperion_II_v3", "LC M2505 2024-08-29-0900", ia[i], v[i], up[i] / v[i], Atm(97790, f2k(94.2)), 1207 * FT, ia.max(), 3.5,
       "Blue Raven inertial velocity and height.", heavier=(1.17, 1.21))


# Prometheus: TeleMetrum
def load(path):
    r = list(csv.reader(open(path)))
    first = {}
    for i, n in enumerate(x.strip() for x in r[0]):
        first.setdefault(n, i)
    get = lambda n: np.array([float(line[first[n]]) if line[first[n]].strip().lower() not in ("nan", "") else np.nan for line in r[1:]])
    out = {n: get(n) for n in ["time", "pressure", "speed"]}
    keep = np.concatenate([[True], np.diff(out["time"]) > 0])
    return {k: x[keep] for k, x in out.items()}


tm = load(log_path("2022-06-24-serial-5115-flight-0001-TeleMetrum.csv"))
atm = Atm(86444, f2k(93.2))
tt = np.arange(-0.3, 60, 0.01)
p, sp = np.interp(tt, tm["time"], tm["pressure"]), np.interp(tt, tm["time"], tm["speed"])
height = atm.h_from_p(p * 86444 / np.nanmean(p[tt < -0.1]))
apogee_i = np.where((tt > 20) & (sp <= 0.01))[0][0]
i = np.argmin(abs(tt - 5.4))
apogee = height[: apogee_i + 1].max()
h0 = apogee - np.trapezoid(sp[i : apogee_i + 1], tt[i : apogee_i + 1])
sin0 = np.sin(np.radians(84))
report("Prometheus", "wert-prometheus-2022", "wert_prometheus_2022_rocketserializer", "Blue Streak", h0, sp[i] / sin0, sin0, atm, 4596 * FT, apogee, 5.4,
       "TeleMetrum vertical speed; the start height is the barometric apogee less the integral of that speed; flight path 6 deg off the vertical (the rail).")
