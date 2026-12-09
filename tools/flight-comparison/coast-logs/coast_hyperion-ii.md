# Coast Cd_eff, hyperion-ii (WERT Hyperion-II, Cesaroni M2505, 2025-08-21)

## Data
* Blue Raven (primary): https://raw.githubusercontent.com/werocketry/Hyperion-II/efda132/flight-data/2025-08-21_primary_blueraven_lr.csv (local `$LFL_LOGS/hyp_br.csv`), 50 Hz, Flight_Time_(s) zero at liftoff (as in measured.data).
* TeleMega (cross-check only): https://raw.githubusercontent.com/werocketry/Hyperion-II/efda132/flight-data/2025-08-21_redundant_telemega.csv (local `$LFL_LOGS/hyp_tm.csv`), ~100 Hz; its clock aligned to the Blue Raven's by least squares on height (offset -0.04 s).

## Method actually used
* Burnout = 3.0 s (fixture burnout_s; Blue Raven Burnout_Coast flag 3.00 s). Coast window = 3.5 s to 23.0 s (Velocity_Up crosses 0 at 24.00 s; stopped 1 s before). No ejection spikes in the Blue Raven velocity inside the window.
* V = sqrt(Velocity_Up^2+Velocity_DR^2+Velocity_CR^2) (log in ft/s, integer resolution = 0.30 m/s; inertial/ground-relative, no wind correction). dV/dt = Savitzky-Golay, window 1.0 s (51 samples), order 2. sin(gamma) = Velocity_Up/V. D/m = -dV/dt - g(h) sin(gamma), g(h) with the 1/r^2 factor. (This is the drag along the velocity vector, so it contains induced drag from any angle of attack.)
* Height for the density: Blue Raven Inertial_Altitude (AGL, ft->m). The barometric altitude lags by 200-600 ft in boost/early coast (inertial 2415 ft vs baro 1802 ft at 4.08 s), so baro-derived h, p and its derivatives were not used. Inertial apogee 9553 ft vs GPS 9646 ft (TeleMega), i.e. inertial under-reads by about 1 %.
* Atmosphere: pad MSL 1207 ft (368 m), pad pressure 97790 Pa (site.pressure_pa), lapse 6.5 K/km, temperature offset so T(pad)=94.2 F=307.7 K (ISA at 368 m is 285.8 K, so offset +21.9 K; this is an in-bay sensor on a sunny day: the real air was probably a few K cooler, 3.7 K cooler = +1.2 % density = -1.2 % Cd). rho at coast start 1.050, at 23 s 0.845 kg/m3. Mach = V/sqrt(1.4*287.05*T(h)).
* m = config 4e08b4ad burnout_mass_kg 18.607 kg; A_ref = 0.015394 m2. OpenRocket: simulation "LC M2505 2024-08-29-0900", variant wind, thrust==0, t>3.0 s, vz>0, t<23.8 s (apogee), 208 samples at 0.05 s, own ISA atmosphere (288 K at 295 m, not the hot day), design mass.

## Noise
* Velocity quantization 1 ft/s gives residual sigma_V = 0.087 m/s about the 1 s quadratic. Formal standard error of the 1 s slope: 0.041 m/s2 (D/m). Independent 1 s windows (second difference of D/m at 1 s spacing, t=5..20 s): scatter 0.096 m/s2. Use the larger one.
* In Cd_eff that is (scatter figure) 0.004 at M0.7, 0.007 at M0.5, 0.012 at M0.4, 0.021 at M0.3, 0.047 at M0.2, 0.08 at M0.17, 0.16 at M0.12, >0.4 below M0.1. Cd_eff bins below M0.2 are not resolved (D/m < 1 m/s2). The per-bin std in the table is the spread of smoothed values inside the bin (not noise); samples inside one bin are correlated over the 1 s smoothing window (50 samples = 1 s), so the number of independent values is about n/50.

## Table (Blue Raven vector method)
| Mach bin | n | Cd_eff mean | Cd_eff std | OR Cd | ratio |
|---|---|---|---|---|---|
| 0.00-0.05 | 28 | -2.953 | 0.614 | 0.472 | -6.259 |
| 0.05-0.10 | 92 | 0.009 | 0.429 | 0.448 | 0.020 |
| 0.10-0.15 | 85 | 0.309 | 0.055 | 0.449 | 0.689 |
| 0.15-0.20 | 83 | 0.538 | 0.036 | 0.451 | 1.191 |
| 0.20-0.25 | 82 | 0.393 | 0.049 | 0.455 | 0.865 |
| 0.25-0.30 | 78 | 0.386 | 0.036 | 0.459 | 0.842 |
| 0.30-0.35 | 73 | 0.433 | 0.011 | 0.463 | 0.933 |
| 0.35-0.40 | 74 | 0.370 | 0.016 | 0.470 | 0.788 |
| 0.40-0.45 | 68 | 0.377 | 0.011 | 0.477 | 0.791 |
| 0.45-0.50 | 62 | 0.410 | 0.005 | 0.485 | 0.846 |
| 0.50-0.55 | 58 | 0.410 | 0.006 | 0.494 | 0.830 |
| 0.55-0.60 | 55 | 0.403 | 0.004 | 0.505 | 0.799 |
| 0.60-0.65 | 51 | 0.403 | 0.001 | 0.517 | 0.778 |
| 0.65-0.70 | 47 | 0.405 | 0.002 | 0.532 | 0.761 |
| 0.70-0.75 | 40 | 0.402 | 0.003 | 0.550 | 0.730 |
| 0.75-0.80 | 0 | - | - | 0.571 | - |
| 0.80-0.85 | 0 | - | - | 0.599 | - |
| 0.85-0.90 | 0 | - | - | 0.642 | - |

Bins above 0.75 contain no coast data (peak speed is at burnout).

## Cross-check: TeleMega axial accelerometer
The TeleMega 'acceleration' column (AltOS, gravity-removed, pad = 0) was used as D_axial/m = -acc*(g0/g_eff) - g0, where g_eff = 10.95 m/s2 is the free-fall value measured by the same accelerometer over t=21.5-24.0 s while V<20 m/s (the accelerometer reads 10.95 instead of 9.81, an 11.7 % scale/offset error; raw sample noise 1.5 m/s2 per sample, 1 s SG: 0.15 m/s2). Result: axial Cd about 0.29-0.34 for M 0.2-0.7 (ratio to OpenRocket 0.63-0.69), i.e. 15-25 % below the vector method. If the 11.7 % is treated as an offset rather than a scale, axial Cd is 0.32-0.38 (ratio 0.69-0.74). So the accelerometer calibration is uncertain at the 10 % level and the two methods bracket 0.30-0.40; the BR vector value (0.40) is the primary because it needs no accelerometer scale. The vector method returns higher drag than the axial one by 15-20 %; a sustained axis-to-velocity angle would do that (see tilt).

## Uncertainty / caveats
* Mass +/-5 %: Cd_eff scales linearly, +/-5 % (the flown mass is unknown; the .ork's launch mass for the M2505 config is 22.03 kg).
* Density +/-3 %: Cd_eff -/+3 % (temperature in-bay, pressure scaling, hot day).
* Wind/ground speed: the velocity is inertial (ground-relative); with about 3-6 m/s of wind the air-relative speed differs by up to a few % at V<100 m/s, little at V>150 m/s. Median horizontal ground speed in coast 9.1 m/s.
* Tilt: Blue Raven Tilt_Angle in the coast window: 5/50/95 percentile 12.4/19.9/41.8 deg (8.6 deg at burnout, rising to 40 deg at 20 s and 75 deg at 23 s), while the velocity-vector flight-path angle from vertical is 1.9/4.4/11.0 deg. If the logged tilt is real (it is gyro-integrated and may drift; it cannot be checked here), the axis-to-velocity angle reaches 10-20 deg and Cd_eff here includes the extra drag from that angle of attack, so it is an upper bound on the axial zero-AoA drag. The TeleMega axial-accelerometer value (lower by 15-25 %) is consistent with that.
* Rocket spin/roll and the stored OpenRocket sim being the L=M2505 hot-day design are not corrected.
