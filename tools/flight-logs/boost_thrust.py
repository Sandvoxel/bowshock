#!/usr/bin/env python3
"""The thrust the logged acceleration implies, against the curve Bowshock flies: the six fixtures whose logs carry an accelerometer and whose mass is weighed
(HMC Adventurer, four flights of June 2022), sourced (Prometheus) or the design file's (Hyperion-II). Prints the tables of docs/research/boost-speed.md
(kept as boost_thrust.md: `python3 boost_thrust.py > boost_thrust.md`).

  LFL_LOGS=<log-dir>      the raw logs: HMC=1 ./fetch-logs.sh <log-dir>
  BOOST_DUMP=<dump-dir>   Bowshock's flights: cargo run --release -p bowshock-sim --example boost_dump -- <dump-dir>

Method:
  * a(t): the proper axial acceleration. Adventurer: the Teensy logger's ICM-20948 below 15 g and its H3LIS331 above, each with its pad offset (as
    hmc_adventurer.py; the two agree: the speed 0.4 s after burnout integrated forward through the H3LIS and backward from the apogee through the ICM alone differ
    by 0.3-1.6 %). Prometheus and Hyperion: the Altus Metrum `acceleration` column (axial, the pad's 1 g removed) plus g cos(rail angle); Hyperion also the time
    derivative of the Blue Raven's three-axis inertial speed plus g sin(path angle).
  * F(t) = m(t) a(t) + D(t). m: the scorecard's launch mass less the propellant in proportion to the impulse so far. D: the model's drag at that time scaled by
    (measured speed / model speed)^2; 4-10 % of the impulse, and the residual "thrust" in the second after burnout (should be 0) is printed as its check.
  * Impulse: the integral of F from first motion (a > 1.3 g) until the smoothed F falls below 2 % of its peak.
  * Budget of the speed 0.5 s after the curve's burnout: a one-dimensional replay of the model's flight (its mass, path angle and drag history; it reproduces the
    model's speed to 0.1 m/s) with (1) the model's thrust, (2) the certified curve without the ambient-pressure term, (3) that curve scaled to the measured
    impulse, (4) the measured thrust.
"""
import csv
import json
import os

import numpy as np
from scipy.optimize import least_squares
from scipy.signal import savgol_filter

from hmc_adventurer import FLIGHTS as ADV, parse

LOGS = os.environ.get("LFL_LOGS", ".")
DUMP = os.environ.get("BOOST_DUMP", ".")
G0, FT = 9.80665, 0.3048
META = {m["id"]: m for m in json.load(open(os.path.join(DUMP, "meta.json")))}


def model(fid):
    return np.genfromtxt(os.path.join(DUMP, f"{fid}.csv"), delimiter=",", names=True)


def motor(fid):
    return np.genfromtxt(os.path.join(DUMP, f"{fid}.motor.csv"), delimiter=",", names=True)


def altus(name):
    """An AltosUI csv as {column: array}; the second `altitude` column (GPS) is `altitude_gps`."""
    r = csv.reader(open(os.path.join(LOGS, name)))
    head = [x.strip() for x in next(r)]
    skip = {head.index("call"), head.index("state_name")}
    rows = []
    for x in r:
        rows.append([np.nan if i in skip or v.strip() in ("", "NaN") else float(v) for i, v in enumerate(x[: len(head)])])
    a, d = np.array(rows), {}
    for i, n in enumerate(head):
        d[n + "_gps" if n in d else n] = a[:, i]
    return d


def blue_raven():
    r = csv.reader(open(os.path.join(LOGS, "hyp_br.csv")))
    head = next(r)
    rows = [x for x in r if len(x) > 30]
    col = lambda n: np.array([float(x[head.index(n)]) for x in rows])
    v = np.sqrt(col("Velocity_Up") ** 2 + col("Velocity_DR") ** 2 + col("Velocity_CR") ** 2) * FT
    return col("Flight_Time_(s)"), v, col("Velocity_Up") * FT, col("Inertial_Altitude") * FT, col("Tilt_Angle_(deg)")


def adventurer(fid):
    """(t from liftoff, proper axial acceleration m/s2, the ICM channel alone, time of apogee)."""
    d = parse(os.path.join(LOGS, ADV[fid][0]))
    icm, lis, ms5 = d["icm"], d["lis"], d["ms5"]
    t0 = icm[0, 0]
    ti, ay, tl, yh = (icm[:, 0] - t0) / 1e6, icm[:, 1] / 1000.0, (lis[:, 0] - t0) / 1e6, lis[:, 1]
    pad_h, pad_i = np.median(yh[tl < tl[0] + 5]), np.median(ay[ti < ti[0] + 5])
    lift = next(tl[i] for i in np.where(yh - pad_h + 1 > 3)[0] if np.all(yh[i : i + 50] - pad_h + 1 > 2.5))
    tm, pm = (ms5[:, 0] - t0) / 1e6 - lift, ms5[:, 1]
    msk = (tm > 8) & (tm < 40)
    t_ap = tm[msk][np.argmin(savgol_filter(pm[msk], max(5, int(2.0 / np.median(np.diff(tm[msk]))) | 1), 2))]
    ap = (ti - lift > t_ap - 0.5) & (ti - lift < t_ap + 0.5)
    off = 0.5 * ((pad_i - 1.0) + (np.median(ay[ap]) + 0.003))
    t = np.arange(-0.5, t_ap + 1, 0.001)
    ai, al = np.interp(t, ti - lift, ay) - off, np.interp(t, tl - lift, yh) - pad_h + 1.0
    return t, np.where(ai < 15.0, ai, al) * G0, ai * G0, t_ap


def forward(t, a, m, t0):
    """Speed along the path and height from the proper axial acceleration; gravity along the model's path angle; at rest before t0."""
    sg = np.sin(np.clip(np.interp(t, m["t"], m["gamma"]), 0.05, 1.6))
    dt = np.gradient(t)
    v = np.cumsum(np.where(t < t0, 0, a - G0 * sg) * dt)
    return v, np.cumsum(v * sg * dt), sg


def times(t, f, lo, hi):
    """(duration above 5 % of the peak, time from 10 to 90 % of the impulse) of a thrust trace."""
    q = (t >= lo) & (t <= hi)
    tt, ff = t[q], np.clip(f[q], 0, None)
    c = np.where(ff > 0.05 * ff.max())[0]
    j = np.cumsum(ff * np.gradient(tt))
    j /= j[-1]
    return tt[c[-1]] - tt[c[0]], np.interp(0.9, j, tt) - np.interp(0.1, j, tt)


def reconstruct(fid, t, a, smooth):
    m, M, mo = model(fid), META[fid], motor(fid)
    t0 = t[np.where((a > 1.3 * G0) & (t > -0.4))[0][0]]
    v, _, _ = forward(t, a, m, t0)
    vm, dm = np.interp(t, m["t"], m["speed"]), np.interp(t, m["t"], m["drag"])
    drag = np.where(vm < 5, 0, dm * (np.clip(v, 0, None) / np.maximum(vm, 1.0)) ** 2)
    jc = np.concatenate([[0], np.cumsum(0.5 * (mo["thrust"][1:] + mo["thrust"][:-1]) * np.diff(mo["t"]))])
    frac = np.clip(np.interp(t, mo["t"], jc / jc[-1]), 0, 1)
    dt = np.gradient(t)
    for _ in range(3):
        mass = M["dry_mass"] + M["motor_mass"] - M["prop_mass"] * frac
        f = np.where(t < t0, 0, mass * a + drag)
        fs = savgol_filter(f, max(5, int(smooth / np.median(dt)) | 1), 2)
        ipk = np.argmax(np.where(t < M["burn"] + 1, fs, 0))
        end = np.where((t > t[ipk]) & (fs < 0.02 * fs[ipk]))[0][0]
        j = np.cumsum(np.where((t >= t0) & (t <= t[end]), f, 0) * dt)
        frac = np.clip(j / j[-1], 0, 1)
    after = (t > t[end] + 0.3) & (t < t[end] + 1.3)
    tc = np.arange(0, mo["t"][-1] + 0.001, 0.001)
    return dict(
        id=fid, t=t, t0=t0, f=fs, mass=mass, v=v, impulse=j[-1], t_end=t[end] - t0, residual=f[after].mean(), drag_share=np.sum(np.where((t >= t0) & (t <= t[end]), drag, 0) * dt) / j[-1],
        times=times(t, fs, t0, t[end] + 0.3), times_cert=times(tc, np.interp(tc, mo["t"], mo["thrust"]), 0, tc[-1]),
    )


def budget(r):
    """Speed 0.5 s after the curve's burnout for the model's thrust, the certified curve, that curve at the measured impulse, and the measured thrust."""
    m, M, mo = model(r["id"]), META[r["id"]], motor(r["id"])
    dt = 0.001
    t = np.arange(0, M["burn"] + 0.5, dt)
    f_model, f_cert = np.interp(t, m["t"], m["thrust"]), np.interp(t, mo["t"], mo["thrust"], right=0)
    f_meas = np.where(t <= r["t_end"], np.interp(t + r["t0"], r["t"], r["f"]), 0)
    dm, vm = np.interp(t, m["t"], m["drag"]), np.interp(t, m["t"], m["speed"])
    sg = np.sin(np.clip(np.interp(t, m["t"], m["gamma"]), 0.05, 1.6))
    mass_model, mass_meas = np.interp(t, m["t"], m["mass"]), np.interp(t + r["t0"], r["t"], r["mass"])

    def fly(f, mass):
        v = 0.0
        for i in range(len(t)):
            acc = (f[i] - (dm[i] * (v / max(vm[i], 1)) ** 2 if vm[i] > 5 else 0)) / mass[i] - G0 * sg[i]
            v += 0 if (v <= 0 and acc < 0) else acc * dt
        return v

    i_cert = np.trapezoid(f_cert, t)
    return vm[-1], fly(f_model, mass_model), fly(f_cert, mass_model), fly(f_cert * np.trapezoid(f_meas, t) / i_cert, mass_model), fly(f_meas, mass_meas), np.trapezoid(f_model, t) / i_cert


def rail_exit(r):
    m, M = model(r["id"]), META[r["id"]]
    s = np.cumsum(np.clip(r["v"], 0, None) * np.gradient(r["t"]))
    sm = np.cumsum(m["speed"] * np.gradient(m["t"]))
    return r["v"][np.argmax(s >= M["rail"])], m["speed"][np.argmax(sm >= M["rail"])]


def gps_scale(d, t, z, lo, hi):
    """Factor on an inertial height history and the lag of the GPS that fit the GPS altitude fixes between lo and hi seconds."""
    tg, g = d["time"], d["altitude_gps"]
    ok = np.isfinite(g)
    tg, g = tg[ok], g[ok]
    new = np.where(np.diff(g) != 0)[0] + 1
    tg, g = tg[new], g[new] - g[0]
    q = (tg > lo) & (tg < hi)
    return least_squares(lambda p: p[0] * np.interp(tg[q] - p[1], t, z) - g[q], [1, 0.5]).x


def main():
    runs = []
    for fid in ADV:
        t, a, ai, t_ap = adventurer(fid)
        r = reconstruct(fid, t, a, 0.05)
        # the speed 0.4 s after burnout: forward through the high-g sensor, and backward from the apogee through the ICM alone
        m = model(fid)
        v, z, sg = forward(t, a, m, r["t0"])
        sg[t > m["t"][-1]] = 1
        back = np.zeros(len(t))
        iap = np.argmin(abs(t - t_ap))
        for i in range(iap, 0, -1):
            back[i - 1] = back[i] - (ai[i] - G0 * sg[i]) * 0.001
        k = np.argmin(abs(t - (META[fid]["burn"] + 0.4)))
        r.update(label="Teensy", check=f"forward {v[k]:.1f}, backward from apogee {back[k]:.1f} m/s at burnout + 0.4 s; height at apogee {z[iap]:.0f} m")
        runs.append(r)
    tt = np.arange(-0.3, 35, 0.01)
    prom = "wert-prometheus-2022"
    for label, name in [("TeleMetrum", "2022-06-24-serial-5115-flight-0001-TeleMetrum.csv"), ("TeleMega", "2022-06-24-serial-6583-flight-0003-TeleMega.csv")]:
        d = altus(name)
        ok = np.isfinite(d["acceleration"])
        a = np.interp(tt, d["time"][ok], d["acceleration"][ok]) + G0 * np.cos(META[prom]["angle"]) - np.nanmean(d["acceleration"][d["time"] < -0.1])
        r = reconstruct(prom, tt, a, 0.1)
        v, z, _ = forward(tt, a, model(prom), r["t0"])
        k, lag = gps_scale(d, tt, z, 12, 28)
        r.update(label=label, check=f"peak {v.max():.1f} m/s; GPS heights 12-28 s are {k:.3f} of the integrated height (GPS lag {lag:.2f} s)")
        runs.append(r)
    hyp = "hyperion-ii"
    d = altus("hyp_tm.csv")
    ok = np.isfinite(d["acceleration"])
    a = np.interp(tt, d["time"][ok], d["acceleration"][ok]) + G0 * np.cos(META[hyp]["angle"])
    r = reconstruct(hyp, tt, a, 0.1)
    tb, vb, vub, zb, tilt = blue_raven()
    c = np.cos(np.radians(np.interp(tt, tb, tilt)))
    vt = np.cumsum(np.where(tt < r["t0"], 0, a - G0 * c) * 0.01)
    k, lag = gps_scale(d, tt, np.cumsum(vt * c * 0.01), 10, 23)
    r.update(label="TeleMega", check=f"peak {vt.max():.1f} m/s (gravity along the Blue Raven's tilt); GPS heights 10-23 s are {k:.3f} of the integrated height (GPS lag {lag:.2f} s)")
    runs.append(r)
    t2 = np.arange(-0.5, 30, 0.02)
    vv, vu = np.interp(t2, tb, vb), np.interp(t2, tb, vub)
    a = savgol_filter(vv, 5, 2, deriv=1, delta=0.02) + G0 * np.where(vv > 1, np.clip(vu / np.maximum(vv, 1), 0, 1), 1.0)
    r = reconstruct(hyp, t2, a, 0.1)
    k, lag = gps_scale(d, tb, zb, 10, 23)
    r.update(label="Blue Raven", check=f"peak {vb.max():.1f} m/s; GPS heights 10-23 s are {k:.3f} of its inertial height (GPS lag {lag:.2f} s)")
    runs.append(r)

    print("### Thrust from the logged acceleration\n")
    print("| flight | logger | impulse, measured / certified N s | ratio | model's impulse / certified | time above 5 % of peak, measured / curve s | 10-90 % of impulse, measured / curve s | drag share of the impulse | residual after burnout N | rail exit, measured / model m/s |")
    print("|---|---|---|---|---|---|---|---|---|---|")
    budgets = []
    for r in runs:
        M = META[r["id"]]
        b = budget(r)
        budgets.append(b)
        (b5, b19), (c5, c19) = r["times"], r["times_cert"]
        ve, vme = rail_exit(r)
        print(f"| {r['id']} | {r['label']} | {r['impulse']:.0f} / {M['impulse']:.0f} | {r['impulse'] / M['impulse']:.3f} | {b[5]:.3f} | {b5:.2f} / {c5:.2f} ({100 * (b5 / c5 - 1):+.0f} %) | {b19:.2f} / {c19:.2f} ({100 * (b19 / c19 - 1):+.0f} %) | {100 * r['drag_share']:.1f} % | {r['residual']:+.0f} | {ve:.1f} / {vme:.1f} |")
    print("\n### Where the speed 0.5 s after burnout comes from\n")
    print("| flight | logger | model m/s | replay of the model | certified curve, no ambient-pressure term | that curve at the measured impulse | measured thrust | ambient-pressure term | impulse per unit mass | shape and timing | total |")
    print("|---|---|---|---|---|---|---|---|---|---|---|")
    for r, (vm, v1, v2, v3, v4, _) in zip(runs, budgets):
        p = lambda x: f"{100 * x / v4:+.1f} %"
        print(f"| {r['id']} | {r['label']} | {vm:.1f} | {v1:.1f} | {v2:.1f} | {v3:.1f} | {v4:.1f} | {p(v1 - v2)} | {p(v2 - v3)} | {p(v3 - v4)} | {p(v1 - v4)} |")
    print("\n### Instrument checks\n")
    for r in runs:
        print(f"* {r['id']}, {r['label']}: {r['check']}.")


if __name__ == "__main__":
    main()
