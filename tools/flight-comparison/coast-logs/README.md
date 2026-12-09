# Measured coast drag of the `.ork` flights

What `docs` cites as "the measured coast Cd" of the like-for-like flight comparison (`tools/flight-comparison/run.sh`): the coast-phase drag coefficient the flight logs imply, by Mach number, next to OpenRocket's own coast Cd of the stored simulation.

* `coast_<id>.md`: per flight, the data source (raw log URL and commit), the burnout time used, the method actually run, the noise estimate and the table; `coast_<id>.csv` (and `_w41.csv`, a 2 s smoothing window, for the UND flights): the table.
* Method (all flights): after burnout `D/m = -dV/dt - g sin(gamma)` (or the axial accelerometer where the log has one: Prometheus' TeleMetrum), `Cd_eff = 2 m (D/m) / (rho V^2 A_ref)`, `m` and `A_ref` of the OpenRocket configuration (the flown mass is unknown: Cd_eff carries ±5 % from it), `rho` from the pad pressure and temperature with the ISA lapse (the pad temperatures are in-bay sensors), 1 s Savitzky-Golay derivatives.
* The scripts (`coastlib.py`, `hyp*.py`, `wert*.py`, `itz*.py`, `coastB.py`, `fitB.py`, `mdB.py`) are the ones that produced the tables. They need numpy and scipy and run **from this directory** (some load one another by relative name). Where their inputs are:
  * `LFL_LOGS`: a directory with the raw flight logs under the names the tables use (`m0305_P.csv`, `hyp_br.csv`, ...). The logs belong to their teams and are not copied into the repository; `./fetch-logs.sh <dir>` downloads every one from the URL (pinned to a commit) that each `coast_<id>.md` lists under *Data source*.
  * `LFL_REF`: OpenRocket's harness output for the seven `.ork` files, the `ref` directory that `tools/flight-comparison/run.sh` fills (`<workdir>/ref`; `tools/openrocket-harness/run.sh <file.ork> <dir>` makes one).
  * Outputs (`coast_<id>.csv`, `coast_<id>_w41.csv`, `coast_<id>.md`, `coastB_*.pkl`) are written to the current directory.
  * Order: `python3 coastB.py` and `python3 coastB.py 41` (the 1 s and 2 s windows; a further argument skips writing the csv), `python3 mdB.py` (UND tables, from the two), `python3 hyp_out.py`, `python3 wert_out.py`, `python3 itz_out.py`. `fitB.py <dt_start> <dt_end> <mass_scale>` is the constant-Cd fit quoted in the UND tables.
* `und-2024-scale` has no table: Mach 0.03-0.16 and a deceleration below the noise.
