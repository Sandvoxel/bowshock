#!/usr/bin/env python3
"""Coast-phase Cd of the HMC Madcow Adventurer (the airframe whose mass without motor was weighed), four flights of June 2022, from the course's
Teensy logger files. Writes coast_<fixture id>.csv (Mach bin, samples, mean and spread of Cd) to the current directory and prints the tables.

  LFL_LOGS=<log-dir> python3 hmc_adventurer.py        # logs: HMC=1 ./fetch-logs.sh <log-dir> (about 240 MB)

Method (docs/research/base-drag.md section 4.1):
  * axial specific force = the logger's ICM-20948 axial channel `ya` (milli-g, +1 g on the pad). In the coast it is -D/m: no attitude is needed.
  * zero offset = mean of (pad reading - 1 g) and (the reading in the second around apogee + 0.003 g, the drag at the apogee's horizontal speed).
  * speed: the point-mass equations integrated BACKWARD from the apogee (time of the smoothed MS5611 pressure minimum; horizontal speed there from the
    on-board GPS), dv/dt = -(D/m) v/|v| - g z, so the boost, where this sensor saturates at 16 g, is not used.
  * density = logged static pressure / (R T), T = the fixture's pad temperature less 6.5 K/km of pressure height; Mach = v / sqrt(1.4 R T).
  * Cd = 2 m (D/m) / (rho v^2 A_ref): m = the weighed 2.04 kg plus the catalogue motor's burnt-out mass (the scorecard's mass after burnout), A_ref of the
    2.264 in tube. D/m is a 1 s mean; bins start 0.4 s after the scorecard's burnout time.
"""
import os
import pickle

import numpy as np
from scipy.signal import savgol_filter

LOGS = os.environ.get("LFL_LOGS", ".")
R, G0, A_REF = 287.05, 9.80665, 0.002597
# fixture id: (log file, horizontal speed at apogee m/s (GPS), pad temperature K (fixture), mass after burnout kg, burnout s after liftoff (scorecard))
FLIGHTS = {
    "hmc-adventurer-2022-j530-a": ("20220610_ADV_J530_Trimmed.TXT", 12.8, 307.59, 2.392, 2.09),
    "hmc-adventurer-2022-j825r": ("22020609_Adv_J825R_F1_Trimmed.TXT", 13.0, 304.26, 2.415, 1.11),
    "hmc-adventurer-2022-j570w": ("20220610_ADV_J570_Trimmed.TXT", 12.8, 298.71, 2.378, 2.05),
    "hmc-adventurer-2022-j530-b": ("20220611_Adv_J530_Trimmed.TXT", 39.6, 304.82, 2.392, 2.10),
}


def parse(fn):
    """(time us, axial ICM milli-g), (time us, axial high-g LIS g), (time us, pressure Pa) of a Teensy logger file; cached beside it."""
    cache = fn + ".axial.pkl"
    if os.path.exists(cache):
        return pickle.load(open(cache, "rb"))
    icm, lis, ms5 = [], [], []
    with open(fn, errors="replace") as f:
        for line in f:
            p = line.split(",")
            try:
                if p[0] == "ICM":
                    icm.append((float(p[2]), float(p[6])))
                elif p[0] == "LIS":
                    lis.append((float(p[2]), float(p[6])))
                elif p[0] == "MS5":
                    ms5.append((float(p[2]), float(p[6])))
            except (ValueError, IndexError):
                pass
    d = {k: np.array(v) for k, v in dict(icm=icm, lis=lis, ms5=ms5).items()}
    pickle.dump(d, open(cache, "wb"))
    return d


def reduce(d, vh, t_pad, mass):
    icm, lis, ms5 = d["icm"], d["lis"], d["ms5"]
    t0 = icm[0, 0]
    ti, ay = (icm[:, 0] - t0) / 1e6, icm[:, 1] / 1000.0
    tl, yh = (lis[:, 0] - t0) / 1e6, lis[:, 1]
    pad_h = np.median(yh[tl < tl[0] + 5])
    liftoff = next(tl[i] for i in np.where(yh - pad_h + 1 > 3)[0] if np.all(yh[i : i + 50] - pad_h + 1 > 2.5))
    pad = np.median(ay[ti < ti[0] + 5])
    ti, tm, pm = ti - liftoff, (ms5[:, 0] - t0) / 1e6 - liftoff, ms5[:, 1]
    msk = (tm > 8) & (tm < 40)
    n = max(5, int(2.0 / np.median(np.diff(tm[msk]))) | 1)
    t_ap = tm[msk][np.argmin(savgol_filter(pm[msk], n, 2))]
    ap = (ti > t_ap - 0.5) & (ti < t_ap + 0.5)
    offset = 0.5 * ((pad - 1.0) + (np.median(ay[ap]) + 0.003))
    tg = np.arange(0.3, t_ap, 0.01)
    cs = np.concatenate([[0], np.cumsum(ay)])
    il, ir = np.searchsorted(ti, tg - 0.5), np.searchsorted(ti, tg + 0.5)
    ir = np.maximum(ir, il + 1)
    dm = -((cs[ir] - cs[il]) / (ir - il) - offset) * G0
    vx, vz = np.zeros(len(tg)), np.zeros(len(tg))
    vx[-1] = vh
    for i in range(len(tg) - 1, 0, -1):
        v = max(np.hypot(vx[i], vz[i]), 1e-6)
        vx[i - 1] = vx[i] + dm[i] * vx[i] / v * 0.01
        vz[i - 1] = vz[i] + (dm[i] * vz[i] / v + G0) * 0.01
    v = np.hypot(vx, vz)
    p = np.interp(tg, tm, savgol_filter(pm, max(5, int(0.6 / np.median(np.diff(tm))) | 1), 2))
    p0 = np.median(pm[(tm < -0.5) & (tm > -30)])
    h = (t_pad / 0.0065) * (1 - (p / p0) ** (R * 0.0065 / G0))
    temp = t_pad - 0.0065 * h
    mach = v / np.sqrt(1.4 * R * temp)
    cd = 2 * mass * dm / (p / (R * temp) * v * v * A_REF)
    return tg, mach, cd, offset, pad - 1.0, t_ap, h[-1]


if __name__ == "__main__":
    for fid, (fn, vh, t_pad, mass, burnout) in FLIGHTS.items():
        t, mach, cd, offset, pad_offset, t_ap, h_ap = reduce(parse(os.path.join(LOGS, fn)), vh, t_pad, mass)
        print(f"\n{fid}: apogee {t_ap:.2f} s after liftoff, {h_ap:.0f} m by the pressure; zero offset {offset:+.4f} g (pad {pad_offset:+.4f} g)")
        rows = ["mach_lo,mach_hi,n,cd_eff_mean,cd_eff_std"]
        for lo in np.arange(0.15, 0.95, 0.05):
            s = (t > burnout + 0.4) & (mach >= lo) & (mach < lo + 0.05)
            if s.sum() > 20:
                rows.append(f"{lo:.2f},{lo + 0.05:.2f},{s.sum()},{cd[s].mean():.4f},{cd[s].std():.4f}")
        print("\n".join(rows))
        open(f"coast_{fid}.csv", "w").write("\n".join(rows) + "\n")
