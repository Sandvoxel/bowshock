#!/usr/bin/env python3
"""Descent rates, deployment altitudes, descent time and landing point of the flights whose logs `fetch-logs.sh` downloads.

    LFL_LOGS=<log-dir> python3 descent.py            # prints a JSON object, per flight and per altimeter: the numbers of the `measured.descent` block of the fixtures
                                                     # (the fixtures' provenance text, canopy list and unscored reasons are written by hand next to them)

The logs belong to their teams and are not copied into the repository (README.md). One altitude series per altimeter (`z`, feet above the pad, barometric where the
instrument is a barometer, GPS where it is a GPS), the same extraction on each:

* apogee: the time of the maximum of the series after a 0.5 s (five samples at least) running median (an ejection charge leaves one-sample spikes);
* landing: the first time after the apogee from which the series stays within 15 ft of the level it settles at (the median of its last 5 s) for 20 s; descent time =
  landing - apogee. A log that ends at touchdown (the GPS ones) settles at its last samples;
* main deployment: the instrument's own event where the log has one (Altus state 7), else the *onset* of the drop of the descent rate: the rate (positive down, least
  squares over a window of 2-3 samples either side) falls below half the median of the 8 s to 2 s before it and stays below 70 % of it for 3 s, and the onset is the last
  time before that at which it is within 10 % of that median. The altitude of the onset is where the canopy starts to slow the rocket (the model, which inflates a canopy
  over 0.2-1.5 s from its deployment, is flown with its main opening there); the altimeter fired earlier by the ejection-and-bag delay. Good to about 1.5 s of fall;
* steady rates: the least-squares slope of altitude against time over an altitude window, positive down. Drogue window: from 25 % to 90 % of the way from the apogee
  down to the main deployment (needs at least 5 samples over 8 s, else there is no steady drogue rate); main window: from the deployment altitude less the larger of
  25 % of it and 150 ft down to the landing level + 50 ft. The windows are stored in the fixture as heights above the landing level and the scorecard applies the same
  window to the model's trajectory (read as the altimeter reads it for a barometric log).
Needs numpy; openpyxl for the Adventurer's Excel files.
"""
import csv, json, os, sys
import numpy as np

LOGS = os.environ.get("LFL_LOGS", "/tmp/lfl")
M2FT = 1 / 0.3048


def clean(t, z):
    """Sorted by time, one sample per time stamp (the Altus files interleave sensor and GPS rows)."""
    ok = np.isfinite(t) & np.isfinite(z)
    t, z = t[ok], z[ok]
    o = np.argsort(t, kind="stable")
    t, z = t[o], z[o]
    keep = np.concatenate([[True], np.diff(t) > 1e-6])
    return t[keep], z[keep]


def isa_height_ft(p):
    """Standard-atmosphere height (ft) of the static pressure `p` (Pa), troposphere."""
    return 145366.45 * (1 - (np.asarray(p) / 101325.0) ** 0.190284)


def median_filter(x, n):
    k = n // 2
    p = np.pad(x, k, mode="edge")
    return np.array([np.median(p[i:i + n]) for i in range(len(x))])


def slope(t, z, lo_t, hi_t):
    m = (t >= lo_t) & (t <= hi_t)
    if m.sum() < 3:
        return np.nan
    return np.polyfit(t[m], z[m], 1)[0]


def extract(t, z, flag_main=None, gps=False, settle_s=5.0):
    """t seconds, z feet above the pad. Returns the descent block."""
    t, z = clean(t, z)
    gap = np.where(np.diff(t) > 30.0)[0]      # a stray time stamp after the end of a log (one 2021 GPS file has one 640 s late)
    if len(gap):
        t, z = t[:gap[0] + 1], z[:gap[0] + 1]
    dt = float(np.median(np.diff(t)))
    zf = median_filter(z, max(3, int(round(0.5 / dt)) | 1))
    ia = int(np.argmax(zf))
    t_apo, z_apo = float(t[ia]), float(zf[ia])
    # the level it settles at
    tail = (t >= t[-1] - settle_s)
    z_ground = float(np.median(z[tail]))
    after = np.where((t > t_apo) & (np.abs(zf - z_ground) <= 10.0))[0]
    # the first time after the apogee from which it stays down (a baro log can dip through the ground level once on a spike)
    i_land = None
    for i in after:
        nxt = (t >= t[i]) & (t <= t[i] + 20.0)
        if np.all(np.abs(zf[nxt] - z_ground) <= 15.0) or (t[-1] - t[i]) < 2.0:
            i_land = int(i)
            break
    t_land = float(t[i_land]) if i_land is not None else float("nan")
    # smoothed descent rate (positive down): 2 s centred least-squares slope
    rate = np.full(len(t), np.nan)
    for i in range(len(t)):
        near = t[max(0, i - 4):i + 5]
        hw = max(1.0, 1.6 * float(np.median(np.diff(near))))   # two to three samples either side, also where a GPS log drops from 10 Hz to 1 Hz
        rate[i] = -slope(t, z, t[i] - hw, t[i] + hw)
    # main deployment: the logged event, else the onset of the drop of the descent rate: the rate (positive down, 2 s least squares) falls below half the median
    # of the 8 s to 2 s before it (not before the apogee) and stays below 70 % of it for 3 s; the onset is the last time before that crossing at which the rate
    # is still within 10 % of that median
    if flag_main is not None:
        t_main = float(flag_main)
        src = "logged event"
    else:
        end = i_land if i_land is not None else len(t) - 1
        t_main, src = None, "not found"
        for i in range(ia, end):
            ti = t[i]
            if ti < t_apo + 2.0 or ti > t[end] - 3.0:
                continue
            pre = rate[(t >= max(ti - 8, t_apo + 1.0)) & (t <= ti - 2)]
            if len(pre) < 3 or not np.isfinite(pre).any():
                continue
            v = float(np.nanmedian(pre))
            nxt = rate[(t >= ti) & (t <= ti + 3)]
            if v > 20.0 and rate[i] < 0.5 * v and np.all(nxt[np.isfinite(nxt)] < 0.7 * v):
                w = (t >= ti - 6) & (t <= ti)
                j = np.where(w & (rate >= 0.9 * v))[0][-1]
                t_main, src = float(t[j]), f"onset of the drop of the descent rate (from {v:.0f} ft/s)"
                break
        if t_main is None:
            print("no main deployment found", file=sys.stderr); t_main = t_apo + 5.0
    if flag_main is not None:
        # the pyro charge and the fall speed spoil the sample at the event: extrapolate the straight line through the 1.3 s before it
        m = (t >= t_main - 1.5) & (t <= t_main - 0.2)
        zm = float(np.polyval(np.polyfit(t[m], z[m], 1), t_main))
    else:
        zm = float(np.interp(t_main, t, zf))
    t_main = float(t_main)
    delta = z_apo - zm
    out = {
        "apogee_s": round(t_apo, 2), "apogee_ft": round(z_apo, 0), "landing_s": round(t_land, 2), "settle_level_ft": round(z_ground, 0),
        "descent_time_s": round(t_land - t_apo, 1), "main_deploy_s": round(t_main, 2), "main_deploy_alt_ft": round(zm, 0), "main_deploy_source": src,
    }
    # drogue window
    hi, lo = z_apo - 0.25 * delta, z_apo - 0.90 * delta
    seg = (t > t_apo) & (t < t_main) & (zf <= hi) & (zf >= lo)
    if delta > 0 and seg.sum() >= 5 and t[seg].max() - t[seg].min() >= 8.0:
        tt = t[seg]
        out["drogue"] = {"window_ft": [round(hi - z_ground), round(lo - z_ground)], "rate_ft_s": round(float(-np.polyfit(tt, z[seg], 1)[0]), 1),
                         "window_s": [round(float(tt.min()), 1), round(float(tt.max()), 1)], "rate_spread_ft_s": round(float(np.nanstd(rate[seg])), 1)}
    else:
        out["drogue"] = None
    hi_m = zm - max(0.25 * zm, 150.0)
    lo_m = z_ground + 50.0
    seg = (t > t_main) & (t < t_land) & (zf <= hi_m) & (zf >= lo_m)
    if seg.sum() >= 5 and t[seg].max() - t[seg].min() >= 4.0:
        tt = t[seg]
        out["main"] = {"window_ft": [round(hi_m - z_ground), round(lo_m - z_ground)], "rate_ft_s": round(float(-np.polyfit(tt, z[seg], 1)[0]), 1),
                       "window_s": [round(float(tt.min()), 1), round(float(tt.max()), 1)], "rate_spread_ft_s": round(float(np.nanstd(rate[seg])), 1)}
    else:
        out["main"] = None
    return out


def und(name):
    r = list(csv.DictReader(open(f"{LOGS}/{name}.csv")))
    return np.array([float(x["Time"]) for x in r]), np.array([float(x["Altitude"]) for x in r])


def altus(name, ground_is_baro=True):
    r = list(csv.reader(open(f"{LOGS}/{name}")))
    h = [x.strip() for x in r[0]]
    rows = r[1:]
    def col(n, k=0):
        idx = [i for i, x in enumerate(h) if x == n][k]
        o = []
        for x in rows:
            try:
                o.append(float(x[idx]))
            except ValueError:
                o.append(np.nan)
        return np.array(o)
    return col, h


def hmc_gps(name):
    """A Featherweight GPS log of the Harvey Mudd course page: ALT (feet MSL) against UNIXTIME, zeroed at the median of the first 20 fixes (the pad). The 2022 files are
    Excel exports (openpyxl), the 2021 files CSV; rows are not in time order and the rate falls from 10 Hz to about 1 Hz in the descent."""
    path = f"{LOGS}/{name}"
    if name.endswith(".xlsx"):
        import openpyxl
        rows = [r for r in openpyxl.load_workbook(path, data_only=True).active.iter_rows(min_row=2, values_only=True) if r[4] is not None and r[5] is not None]
        t = np.array([float(r[4]) for r in rows]); z = np.array([float(r[5]) for r in rows])
        lat = np.array([float(r[6]) for r in rows]); lon = np.array([float(r[7]) for r in rows])
    else:
        rows = list(csv.DictReader(open(path)))
        t = np.array([float(x["UNIXTIME"]) for x in rows]); z = np.array([float(x["ALT"]) for x in rows])
        lat = np.array([float(x["LAT"]) for x in rows]); lon = np.array([float(x["LON"]) for x in rows])
    o = np.argsort(t, kind="stable")
    t, z, lat, lon = t[o], z[o], lat[o], lon[o]
    return t - t[0], z - np.median(z[:20]), lat, lon


def epfl_telemetry(name):
    """EPFL Rocket Team Wildhorn's SRAD telemetry (EuRoC 2022): `;`-separated, time in ms, GPS altitude in metres above sea level (the first row is the pad), about one
    packet per 7-10 s in the descent. Returns feet above the pad."""
    rows = list(csv.reader(open(f"{LOGS}/{name}", encoding="latin1"), delimiter=";"))[1:]
    t = np.array([float(r[0]) / 1000.0 for r in rows]); z = np.array([float(r[4]) for r in rows])
    lat = np.array([float(r[3]) for r in rows]); lon = np.array([float(r[2]) for r in rows])
    i0 = int(np.argmax(z - z[0] > 300.0))      # the telemetry has the pad packets, then nothing until the rocket is 7 km up (no ascent was received)
    pad = z[0]
    return t[i0:] - t[i0], (z[i0:] - pad) * M2FT, lat[i0:], lon[i0:]


HMC = {
    "hmc-adventurer-2022-j530-a": "2022-06-10_Adventurer_J530_17-33-38.xlsx",
    "hmc-adventurer-2022-j570w": "2022-06-10_Adventurere_J570_14-31-04.xlsx",
    "hmc-adventurer-2022-j530-b": "2022-06-11_Adventurer_J530_16-13-26.xlsx",
    "hmc-adventurer-j510w": "20210417_Adventurer_J510W_1_GPS.csv",
    "hmc-adventurer-j530": "20210417_Adventurer_J530_1_GPS.csv",
}


def main():
    res = {}
    if os.path.exists(f"{LOGS}/wildhorn_telemetry.csv"):
        t, z, lat, lon = epfl_telemetry("wildhorn_telemetry.csv")
        e = extract(t, z, settle_s=20.0)
        ia = int(np.argmax(z))
        e["gps_pad"] = [39.3901405, -8.2891569]; e["gps_apogee"] = [float(lat[ia]), float(lon[ia])]; e["gps_landing"] = [float(lat[-1]), float(lon[-1])]
        res["wildhorn-euroc22"] = {"GPS": e}
    for key, name in HMC.items():
        if os.path.exists(f"{LOGS}/{name}"):
            t, z, lat, lon = hmc_gps(name)
            res[key] = {"GPS": extract(t, z, settle_s=5.0)}
            ia = int(np.argmax(z))
            res[key]["GPS"]["gps_pad"] = [float(np.median(lat[:20])), float(np.median(lon[:20]))]
            res[key]["GPS"]["gps_apogee"] = [float(lat[ia]), float(lon[ia])]
            res[key]["GPS"]["gps_landing"] = [float(np.median(lat[-10:])), float(np.median(lon[-10:]))]
    for key, files in [("und-2023-03-05", ["m0305_P", "m0305_S"]), ("und-2023-04-02", ["m0402_P", "m0402_S"]), ("und-2024-fullscale", ["f24_P", "f24_S"]), ("und-2024-scale", ["s24"])]:
        res[key] = {f: extract(*und(f)) for f in files}
    # Prometheus: TeleMetrum and TeleMega barometric height (m -> ft), main = Altus state 7
    for f, k in [("2022-06-24-serial-5115-flight-0001-TeleMetrum.csv", "TeleMetrum"), ("2022-06-24-serial-6583-flight-0003-TeleMega.csv", "TeleMega")]:
        col, _ = altus(f)
        t, hh, st = col("time"), col("height") * M2FT, col("state")
        t_main = t[np.where(st >= 7)[0][0]]
        res.setdefault("wert-prometheus-2022", {})[k] = extract(t, hh, flag_main=t_main)
        la, lo = col("latitude"), col("longitude")
        ok = np.isfinite(la) & (la != 0)
        res["wert-prometheus-2022"][k]["gps_first"] = [float(la[ok][0]), float(lo[ok][0])]
        res["wert-prometheus-2022"][k]["gps_last"] = [float(la[ok][-1]), float(lo[ok][-1])]
    col, _ = altus("hyp_tm.csv")
    t, hh, st = col("time"), col("height") * M2FT, col("state")
    res["hyperion-ii"] = {"TeleMega": extract(t, hh, flag_main=t[np.where(st >= 7)[0][0]])}
    # Itzamna: the SRAD computer's pressure log (fresh samples, 1 Pa), standard-atmosphere height above the pad pressure
    r = list(csv.DictReader(open(f"{LOGS}/itz_baro.csv")))
    pt = [(float(x["log_us"]) * 1e-6, float(x["baro_pressure_pa"])) for x in r if x["baro_pressure_pa"] and x["baro_state"] == "fresh"]
    t0 = np.array([a for a, _ in pt]); p = np.array([b for _, b in pt]); t0 -= t0[0]
    pad = np.median(p[t0 < 2.0])
    res["itzamna-lonestar-2026"] = {"baro": extract(t0, isa_height_ft(p) - isa_height_ft(pad), settle_s=5.0)}
    print(json.dumps(res, indent=1))


if __name__ == "__main__":
    main()
