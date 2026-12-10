#!/usr/bin/env python3
"""Vern Knowles' Angelfire GPS tracks against Bowshock's boost and coast (`docs/research/fresh-holdout-bias.md` section 4).

  ./fetch-knowles.sh <kml-dir>
  KNOWLES_KML=<kml-dir> python3 knowles_coast.py > knowles_coast.md        # run from the repository root or from this directory

For each of the five Angelfire flights with a track (the fixtures `vk-angelfire-*`), the scorecard's own flight is flown with
`cargo run --release -p bowshock-sim --example supersonic_gap -- fly <id> --traj <csv>` (the fixture as it is: recorded launch weight, catalogue motor curve).
From that flight and the GPS track:

  1. the speed of the track against the model's at the same height (heights above the pad, GPS positions differenced over 5 fixes = 0.8 s at the flyer's
     5 fixes per second; a height-matched pair does not depend on the time base or on a lag of the receiver's position filter);
  2. the model's coast flown from a state: a point mass going straight up, dV/dt = -g - Cd(Mach) rho V^2 A / (2 m), with the model's own Cd(Mach), density (from its
     dynamic pressure) and speed of sound by height, taken from its coast samples, and its burnout mass times `k`. Started from (a) the model's own state at its
     burnout, which is the check of the method (the model's own apogee is the answer), (b) the GPS speed at the model's burnout height, (c) the maximum of the GPS speed (9-fix running median)
     (where the coast has begun, whatever the model's burnout height), and (d) as (b) with the mass 10 % and 20 % above the recorded one.

The flight is treated as vertical. Lean takes 0.1-4.9 % of these apogees (table at the end: the energy left in the horizontal speed at the apogee), which is not
taken out of the GPS apogee: it is the GPS apogee as measured, the model's coast is vertical.
"""
import csv
import glob
import json
import math
import os
import re
import subprocess
import sys
import tempfile

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, "..", "..", ".."))
FLIGHTS = os.path.join(ROOT, "crates", "bowshock", "assets", "validation", "flights")
KML = os.environ.get("KNOWLES_KML") or sys.exit("KNOWLES_KML is not set: the directory fetch-knowles.sh wrote")
G = 9.80665
TRACKS = [
    ("k5", "vk-angelfire-2006-m1419w"),
    ("k6", "vk-angelfire-2006-l952w"),
    ("k10", "vk-angelfire-2007-m1419w-a"),
    ("k11", "vk-angelfire-2007-m1419w-b"),
    ("k14", "vk-angelfire-2008-m2500gg"),
]


# the fixture's own note: the 28 May 2006 log has gaps in the boost, so its differenced speeds are not the flight's
UNUSABLE = {"vk-angelfire-2006-m1419w": "gaps in the boost"}


def load_kml(path):
    """Fixes of the track in file order (the phases of the flight are separate placemarks that share their end points), (east m, north m, height m above the first fix)."""
    text = open(path, encoding="latin-1").read()
    pts = []
    for pm in re.findall(r"<Placemark>(.*?)</Placemark>", text, flags=re.S):
        name = re.search(r"<name>(.*?)</name>", pm)
        if name and "Scale" in name.group(1):
            continue
        for c in re.findall(r"<coordinates>(.*?)</coordinates>", pm, flags=re.S):
            seg = []
            for tok in c.split():
                v = [x for x in tok.split(",") if x != ""]
                if len(v) == 3:
                    seg.append(tuple(float(x) for x in v))
            if len(seg) > 5:
                if pts and seg[0] == pts[-1]:
                    seg = seg[1:]
                pts += seg
    lat0 = math.radians(pts[0][1])
    return [
        (i * 0.2, (p[0] - pts[0][0]) * 111194 * math.cos(lat0), (p[1] - pts[0][1]) * 111194, p[2] - pts[0][2]) for i, p in enumerate(pts)
    ]


def ascent(track):
    top = max(range(len(track)), key=lambda i: track[i][3])
    start = next(i for i, x in enumerate(track) if x[3] > 3) - 1
    t0 = track[start][0]
    return [(x[0] - t0,) + x[1:] for x in track[start : top + 1]]


def speeds(t, k=2):
    out = []
    for i in range(k, len(t) - k):
        a, b = t[i - k], t[i + k]
        d = b[0] - a[0]
        v = [(b[j] - a[j]) / d for j in (1, 2, 3)]
        out.append((t[i][3], math.sqrt(sum(x * x for x in v)), t[i][0]))
    return np.array(out)


def fly(fid, workdir):
    traj = os.path.join(workdir, fid + ".csv")
    cmd = ["cargo", "run", "--release", "-q", "-p", "bowshock-sim", "--example", "supersonic_gap", "--", "fly", fid, "--traj", traj]
    subprocess.run(cmd, cwd=ROOT, check=True, capture_output=True)
    rows = list(csv.DictReader(open(traj)))
    return {k: np.array([float(r[k]) for r in rows]) for k in rows[0]}


def coast(model, h, v, mass, area):
    """Point mass going up from (h, v) with the model's coast drag, until it stops."""
    b = np.where(model["thrust"] > 0)[0][-1] + 1
    hc, vc, qc, mc, cdc = (model[k][b:] for k in ("altitude_m", "air_speed", "q", "mach", "cd"))
    rho, snd = 2 * qc / vc**2, vc / mc
    order = np.argsort(mc)
    dt = 0.005
    while v > 0:
        m_ = v / np.interp(h, hc, snd)
        drag = np.interp(m_, mc[order], cdc[order]) * np.interp(h, hc, rho) * v * v * area / (2 * mass)
        v -= (G + drag) * dt
        h += v * dt
    return h


def main():
    print("# Vern Knowles' Angelfire GPS tracks against the boost and coast of the scorecard's flights\n")
    print(f"Made by `knowles_coast.py` at HEAD `{subprocess.run(['git','rev-parse','--short','HEAD'],cwd=ROOT,capture_output=True,text=True).stdout.strip()}` plus the working tree (method in the script's header and `docs/research/fresh-holdout-bias.md` section 4). Tracks: `fetch-knowles.sh`.\n")
    work = tempfile.mkdtemp()
    ratio, coast_rows, lean = [], [], []
    for key, fid in TRACKS:
        fx = json.load(open(os.path.join(FLIGHTS, fid + ".json")))
        area = math.pi / 4 * (fx["nose"]["diameter"] * 0.0254) ** 2
        m = fly(fid, work)
        t = ascent(load_kml(os.path.join(KML, key + ".kml")))
        s = speeds(t)
        h_apo = t[-1][3]
        b = np.where(m["thrust"] > 0)[0][-1] + 1
        hb, vb, mb = m["altitude_m"][b], m["air_speed"][b], m["mass"][b]
        cells = []
        for h in (100, 250, 500, 1000, 1500):
            g = s[abs(s[:, 0] - h) < 30]
            cells.append(f"{np.interp(h, m['altitude_m'], m['air_speed']) / g[:, 1].mean():.2f}" if len(g) else "-")
        ratio.append(f"| {fid} | {' / '.join(cells)} | {hb:.0f} |")
        own = coast(m, hb, vb, mb, area)
        gv = s[abs(s[:, 0] - hb) < 30][:, 1].mean()
        # the maximum of the speed: a parabola through the speeds within 150 m of the highest 9-fix running median (one spike of the track is not the maximum)
        smooth = np.array([np.median(s[max(0, j - 4) : j + 5, 1]) for j in range(len(s))])
        h_at = s[np.argmax(smooth), 0]
        w = s[abs(s[:, 0] - h_at) < 150]
        c2, c1, c0 = np.polyfit(w[:, 0], w[:, 1], 2)
        pk = (-c1 / (2 * c2), c0 - c1 * c1 / (4 * c2))
        row = [fid, f"{h_apo:.0f}", f"{own:.0f} ({100 * (own / m['altitude_m'].max() - 1):+.1f} % of the model's own {m['altitude_m'].max():.0f})"]
        for lab, (h0, v0), k in (("b", (hb, gv), 1.0), ("c", (pk[0], pk[1]), 1.0), ("b10", (hb, gv), 1.10), ("b20", (hb, gv), 1.20)):
            a = coast(m, h0, v0, mb * k, area)
            row.append(f"{a:.0f} ({100 * (a / h_apo - 1):+.1f} %)" + (f" from {v0:.0f} m/s at {h0:.0f} m" if lab in "bc" else ""))
        if fid in UNUSABLE:
            row[0] += " (track not used: " + UNUSABLE[fid] + ")"
        coast_rows.append("| " + " | ".join(row) + " |")
        # horizontal speed at the apogee from the full track
        full = load_kml(os.path.join(KML, key + ".kml"))
        ia = max(range(len(full)), key=lambda j: full[j][3])
        p, q = full[ia - 5], full[ia + 5]
        vh = math.hypot(q[1] - p[1], q[2] - p[2]) / (q[0] - p[0])
        dr = math.hypot(full[ia][1], full[ia][2])
        lean.append(f"| {fid} | {dr:.0f} m ({100 * dr / h_apo:.0f} %) | {vh:.1f} | {100 * vh * vh / (2 * G) / h_apo:.1f} |")
    print("## 1. Speed of the model against the track, at the same height\n")
    print("| flight | model / GPS at 100 / 250 / 500 / 1000 / 1500 m | model burnout height m |\n|---|---|---|")
    print("\n".join(ratio))
    print("\n## 2. The model's coast from a state, against the GPS apogee (m above the pad)\n")
    print("Columns: the GPS apogee; the method check (the point mass from the model's own burnout state, against the model's own apogee); (b) from the GPS speed at the model's burnout height; (c) from the maximum of the GPS speed (a parabola through the speeds within 150 m of it), a lower bound because the motor's tail still pushes there; (d), (e) as (b) with the burnout mass 10 % and 20 % above the recorded one. Percent is against the GPS apogee.\n")
    print("| flight | GPS apogee | method check | (b) GPS state at the model's burnout | (c) GPS speed maximum | (d) mass +10 % | (e) mass +20 % |\n|---|---|---|---|---|---|---|")
    print("\n".join(coast_rows))
    print("\n## 3. Lean\n")
    print("| flight | apogee downrange | horizontal speed at apogee m/s | v^2/2g as % of the apogee height |\n|---|---|---|---|")
    print("\n".join(lean))


main()
