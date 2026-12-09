# Coast Cd_eff, wert-prometheus-2022 (WERT Prometheus, Cesaroni M1520, Spaceport America 2022-06-24)

## Data
* TeleMetrum serial 5115 (primary): https://raw.githubusercontent.com/RocketPy-Team/RocketPy/d703905/data/rockets/prometheus/2022-06-24-serial-5115-flight-0001-TeleMetrum.csv (local `$LFL_LOGS/2022-06-24-serial-5115-flight-0001-TeleMetrum.csv`), ~100 Hz, time zero at liftoff; columns acceleration, pressure, height, speed, state_name.
* TeleMega serial 6583 (cross-check): https://raw.githubusercontent.com/RocketPy-Team/RocketPy/d703905/data/rockets/prometheus/2022-06-24-serial-6583-flight-0003-TeleMega.csv (local `$LFL_LOGS/2022-06-24-serial-6583-flight-0003-TeleMega.csv`); its clock aligned to the TeleMetrum's by least squares on height (offset +0.08 s). Its `speed` column is NaN in coast, so the TeleMetrum speed (time-shifted) supplies V for it.
* Duplicate timestamps (repeated rows) were dropped before resampling to a uniform 100 Hz grid.

## Method actually used
* Burnout 4.9 s (fixture; TeleMetrum state 'coast' from 4.96 s, TeleMega 4.85 s). Coast window 5.4 s to 28.34 s: apogee = first time the TeleMetrum speed reaches 0 = 29.34 s; stopped 1 s earlier. The ejection-charge spike is at 29.59 s (height drop to 3813 m for one sample, pressure 53064 Pa), outside the window. Samples with V<3 m/s excluded.
* The Altus `acceleration` column (m/s2, gravity removed, 0 at the pad) is the axial accelerometer: in coast it equals (-D_axial/m) - g. g was calibrated from the same sensor: mean acceleration over the last 2 s before apogee with V<12 m/s (drag there <0.03 m/s2) = -9.565 m/s2 (n=128, sigma 0.11) against g0 = 9.807, i.e. scale 1.025 (or a 0.24 m/s2 offset). Primary: D/m = -(acc_SG1s * g0/9.565) - g0, SG window 1.0 s, order 2 (quantization of the raw column is 0.53 m/s2). Offset-only treatment gives 2-3 % lower Cd (table below). Axial acceleration needs no tilt correction (it is the axial component by construction; any normal force is not in it).
* V = TeleMetrum `speed` (Altus filtered vertical velocity; no horizontal component is logged, no tilt column is populated). For tilt t from vertical V_true = V/cos(t): a 10 deg tilt makes V 1.5 % higher and Cd_eff 3 % lower. Wind 4.5 mph at the pad; rod 6 deg.
* Density: pad MSL 4596 ft (1401 m), pad pressure 86444 Pa (= the TeleMetrum pad value 86443), lapse 6.5 K/km, temperature offset so T(pad) = 93.2 F = 307.15 K (ISA at 1401 m is 279.0 K, offset +28.1 K). Geometric height obtained from the logged pressure (pressure ratio to the pad value, same temperature profile): 4275 m at apogee versus 3891 m 'height' (pressure altitude) and 4132 m from the GPS, so the assumed temperature profile is about 3 % too warm in height terms (the in-bay sensor reads sun-heated 34 C): true density probably 3-4 % higher than used, Cd_eff 3-4 % lower. rho = 0.911 at 5.5 s, 0.655 at 28.3 s. Mach = V/sqrt(1.4*287.05*T(h)).
* m = config 4c9301c2 burnout_mass_kg 14.737 kg (launch 18.474); A_ref = 0.0153279 m2. OpenRocket: simulation "Blue Streak", variant wind, thrust==0, t>4.897 s, vz>0, t<26.85 s (OpenRocket apogee 3799 m, this simulation used 306.5 K, 86522 Pa, 2 m/s wind), 219 samples.

## Noise
* Acceleration: residual sigma about the 1 s fit 0.158 m/s2 per sample, so the 1 s smoothed value has ~0.02 m/s2 random error; scatter of independent 1 s values (second difference at 1 s spacing, 6-26 s) 0.107 m/s2 (use this). The speed column is filtered, no quantization (residual 0.006 m/s).
* Cd_eff noise from that scatter: 0.003 (M0.8), 0.006 (M0.6), 0.009 (M0.5), 0.014 (M0.4), 0.025 (M0.3), 0.05 (M0.2), 0.09 (M0.15), 0.19 (M0.1). Below M0.2 Cd_eff is not resolved; bins at M0.10-0.20 are scatter, not signal. The per-bin std is the spread of the smoothed values in the bin (not noise). Samples are correlated over 1 s (100 samples), n/100 independent values.

## Table (TeleMetrum accelerometer, scale-calibrated)
| Mach bin | n | Cd_eff mean | Cd_eff std | OR Cd | ratio |
|---|---|---|---|---|---|
| 0.00-0.05 | 78 | -0.125 | 0.245 | - | - |
| 0.05-0.10 | 174 | 0.220 | 0.186 | 0.400 | 0.549 |
| 0.10-0.15 | 169 | 0.658 | 0.068 | 0.401 | 1.640 |
| 0.15-0.20 | 167 | 0.444 | 0.074 | 0.404 | 1.100 |
| 0.20-0.25 | 164 | 0.370 | 0.053 | 0.407 | 0.909 |
| 0.25-0.30 | 160 | 0.354 | 0.033 | 0.411 | 0.861 |
| 0.30-0.35 | 155 | 0.351 | 0.018 | 0.417 | 0.842 |
| 0.35-0.40 | 150 | 0.334 | 0.014 | 0.423 | 0.790 |
| 0.40-0.45 | 144 | 0.325 | 0.012 | 0.430 | 0.756 |
| 0.45-0.50 | 140 | 0.296 | 0.016 | 0.439 | 0.674 |
| 0.50-0.55 | 130 | 0.316 | 0.003 | 0.448 | 0.705 |
| 0.55-0.60 | 123 | 0.316 | 0.001 | 0.460 | 0.688 |
| 0.60-0.65 | 116 | 0.313 | 0.001 | 0.473 | 0.662 |
| 0.65-0.70 | 108 | 0.311 | 0.001 | 0.489 | 0.637 |
| 0.70-0.75 | 101 | 0.311 | 0.001 | 0.508 | 0.612 |
| 0.75-0.80 | 93 | 0.312 | 0.001 | 0.530 | 0.587 |
| 0.80-0.85 | 87 | 0.313 | 0.001 | 0.558 | 0.561 |
| 0.85-0.90 | 36 | 0.319 | 0.002 | 0.604 | 0.528 |
| 0.90-0.95 | 0 | - | - | 0.629 | - |
| 0.95-1.00 | 0 | - | - | 0.625 | - |

## Cross-checks
* Offset-only gravity treatment (TeleMetrum): Cd_eff 0.30-0.31 for M 0.55-0.85 (2-3 % lower).
* Vertical speed derivative (D/m = -dV/dt - g with the same speed column; vertical only): Cd_eff 0.29-0.30 for M 0.3-0.85 (5-7 % below the accelerometer value; the filtered speed lags slightly and the vertical component equals D cos(tilt)); agrees within a few percent, confirming the accelerometer scale.
* TeleMega accelerometer (g_eff 10.37 m/s2 over the same 2 s pre-apogee window, sigma 1.14; noisier): Cd_eff 0.26-0.28 for M 0.3-0.85 (ratio to OR 0.49-0.65), i.e. 12-15 % below the TeleMetrum. The two altimeters disagree by that much (accelerometer calibration/noise); both are far below OpenRocket.

## Uncertainty / caveats
* Mass +/-5 %: Cd_eff +/-5 %; to bring Cd_eff up to OpenRocket's value at M0.8 (0.56) the flown burnout mass would have to be 26 kg instead of 14.7 kg, not credible.
* Density +/-3 % : Cd_eff -/+3 % (plus the 3-4 % hot-bay effect above, making the sign more negative).
* Tilt: not logged (the tilt column is NaN). V is vertical only; with tilt 10 deg Cd_eff 3 % lower; accelerometer is axial, so any AoA drag contribution is not seen as extra drag (axial coefficient). It is the axial drag coefficient, which is lower or equal to a path-axis value.
* Consistency check outside this analysis: the flight reached 3891 m pressure altitude (about 4130 m GPS) with a vertical peak speed of 318 m/s, higher than OpenRocket's 3799 m with a peak of 349 m/s, i.e. OpenRocket loses more energy than the flight did.
