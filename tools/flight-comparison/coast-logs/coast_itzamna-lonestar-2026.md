# Coast Cd_eff, itzamna-lonestar-2026 (UTRGV Itzamna, AeroTech M2500T, Lonestar 2026)

## Data
* GPS (primary): https://raw.githubusercontent.com/Lmx154/RL-RocketPy-Notebook/80c9cd6/data/Lonestar_2026_Itzamina/UTRGV%20GPS%20_03-29-2026_08_47_14.csv (local `$LFL_LOGS/itz_gps.csv`): Featherweight GPS, 10 Hz in flight (a few 0.2-0.4 s gaps, linearly interpolated onto a 0.1 s grid), columns UNIXTIME, ALT (ft MSL), HORZV, VERTV (ft/s, integer), Altitude AGL.
* SRAD flight computer log (axial accelerometers, cross-check): https://raw.githubusercontent.com/Lmx154/RL-RocketPy-Notebook/80c9cd6/data/Lonestar_2026_Itzamina/FLGT0023_TRIMMED.CSV (local `$LFL_LOGS/itz_baro.csv`), imu_az_mps2 (IMU 1, saturates at 58.9 m/s2 in boost) and aux_imu_az_mps2 (IMU 2, wider range), ~92 Hz, microsecond clock. The rocket spins (gz 2-3 rad/s in coast).
* Time base: flight time zero = IMU liftoff (aux az > 11 m/s2). GPS clock aligned to it by least squares on the coast D/m curves: GPS UNIXTIME of liftoff = 1774896433.65 (GPS 'Launch detection' flag turns TRUE at 433.6; GPS speed peak at flight time 3.25 s, consistent with burnout). GPS apogee (VERTV <= 0) at flight time 23.45 s.

## Method actually used
* Burnout = 3.4 s (fixture; Blue Raven 'Time to first burnout'; the IMU axial acceleration crosses zero at 3.3-3.4 s). Coast window 4.0 s (burnout + 0.6 s, because the 1.1 s GPS smoother reaches 0.55 s each way) to 22.45 s (1 s before the GPS apogee). Samples with V < 3 m/s excluded (none). No ejection-charge artefact is in the GPS velocity inside the window.
* GPS vector method: V = sqrt(HORZV^2 + VERTV^2) (ground-relative), dV/dt by Savitzky-Golay over 1.1 s (11 samples, order 2), sin(gamma) = VERTV/V. D/m = -dV/dt - g(h) sin(gamma). Because the flight is strongly tilted (flight-path angle from vertical: 5/50/95 percentile 23/35/75 deg, 22 deg at 4.0 s) the vertical-only analysis is not used. This is drag along the velocity vector, so it includes induced drag from any angle of attack.
* Atmosphere: pad MSL 1362 ft (415 m; GPS pad ALT 1362.3 ft), pad pressure 97120 Pa, lapse 6.5 K/km, offset so T(pad) = 65.9 F = 291.15 K (ISA at 415 m is 285.5 K, offset +5.6 K; the in-bay temperature at a 66 F morning is less biased than on the hot days). Height = GPS ALT - pad ALT. rho 1.069 at 4.0 s, 0.862 at the end. Mach = V/sqrt(1.4*287.05*T(h)).
* m = config 5a86e108 burnout_mass_kg 20.765 kg (launch 25.424 kg); A_ref = 0.0190094 m2. OpenRocket: simulation "ITZAMANA ACCURATE", variant wind, thrust==0, t>4.264 s (OpenRocket burns the supplied .eng for 4.26 s, 0.86 s longer than the logged 3.4 s), vz>0, t<22.90 s, 186 samples, Mach range 0.11-0.89; 6.7 m/s wind, 285.4 K, 101930 Pa. OpenRocket's coast AoA: 95th percentile 1.5 deg.

## Noise
* GPS: velocity residual about the 1.1 s quadratic sigma 0.22 m/s (the quantization is 0.30 m/s); formal slope error 0.21 m/s2 (D/m); scatter of independent 1 s windows (second difference at 1 s spacing, 5-21 s) 0.33 m/s2 (use this). Cd_eff noise per 1.1 s window from it: 0.009 (M0.8), 0.014 (M0.65), 0.025 (M0.5), 0.04 (M0.4), 0.07 (M0.3), 0.10 (M0.25), 0.16 (M0.2). The bin means average n/11 independent windows, so the mean errors are smaller by sqrt(n/11) but are still +/-0.02-0.04 below M0.4. The per-bin std in the table includes true Mach variation and this noise.
* IMU: residual sigma 0.38 m/s2 per sample (about the 1 s fit), 1 s smoothed random error ~0.06 m/s2, scatter of independent 1 s values 0.12 m/s2. The two IMUs differ by 0.33 m/s2 on average in coast after scaling each to 9.74 m/s2 (g cos(rod angle 6.8 deg)) at the pad, so the scale/bias uncertainty is 2-4 % in D/m.

## Table (GPS velocity vector)
| Mach bin | n | Cd_eff mean | Cd_eff std | OR Cd | ratio |
|---|---|---|---|---|---|
| 0.20-0.25 | 37 | 0.408 | 0.055 | 0.584 | 0.698 |
| 0.25-0.30 | 22 | 0.431 | 0.030 | 0.587 | 0.734 |
| 0.30-0.35 | 18 | 0.461 | 0.053 | 0.590 | 0.781 |
| 0.35-0.40 | 15 | 0.456 | 0.020 | 0.594 | 0.768 |
| 0.40-0.45 | 15 | 0.465 | 0.034 | 0.598 | 0.778 |
| 0.45-0.50 | 12 | 0.484 | 0.017 | 0.603 | 0.802 |
| 0.50-0.55 | 12 | 0.454 | 0.022 | 0.608 | 0.747 |
| 0.55-0.60 | 10 | 0.488 | 0.022 | 0.614 | 0.794 |
| 0.60-0.65 | 10 | 0.475 | 0.011 | 0.621 | 0.765 |
| 0.65-0.70 | 8 | 0.498 | 0.013 | 0.629 | 0.792 |
| 0.70-0.75 | 8 | 0.478 | 0.015 | 0.638 | 0.749 |
| 0.75-0.80 | 6 | 0.498 | 0.016 | 0.649 | 0.767 |
| 0.80-0.85 | 7 | 0.502 | 0.021 | 0.661 | 0.759 |
| 0.85-0.90 | 4 | 0.563 | 0.013 | 0.675 | 0.834 |

## Cross-check: SRAD axial accelerometer (mean of the two IMUs, each pad-scaled; V from GPS)
D_axial/m = -az (gravity cancels in a free-flight accelerometer). Result: Cd_eff 0.44 (M0.22), 0.47-0.50 (M0.3-0.65), 0.50-0.54 (M0.7-0.9); ratio to OpenRocket 0.75-0.82. Main IMU alone 0.50-0.55, aux IMU alone 0.38-0.53 (the 4 % scale difference between them). Axial values are 5-10 % above the GPS vector values (GPS 0.41-0.50; the GPS velocity is a filtered Doppler solution, probably lagging, and averaged over 1.1 s), so the two methods agree within the 10 % scale uncertainty; the lack of an AoA surplus in the vector result suggests the axis stayed close to the velocity direction in coast (no body attitude logged to verify). Both are 20-30 % below OpenRocket.

## Uncertainty / caveats
* Mass +/-5 %: Cd_eff +/-5 % (the flown mass is unknown; the ork launch mass is 25.4 kg).
* Density +/-3 %: Cd_eff -/+3 %.
* Wind: GPS speed is ground speed; with 15 mph (6.7 m/s) surface wind the air-relative speed differs by up to +/-6.7 m/s, i.e. +/-2-3 % in V at M0.9 (Cd +/-5 %) and +/-10 % at M0.25 (Cd +/-20 %), sign unknown (rocket weathercocked into the wind; launch into wind assumed headwind makes the true air speed higher than the ground speed, so Cd_eff here is an over-estimate in that case).
* Tilt: no attitude log in the shipped data (the fixture gives tilt 38.1 deg at burnout from the Blue Raven summary). The flight-path angle is 22 deg from vertical at 4.0 s and 35 deg median over the coast, reaching 75 deg at the end of the window. If the axis was at 38 deg, the AoA at burnout would be 16 deg and the vector method would include induced drag.
* GPS timing: alignment uncertainty about 0.1 s (<0.005 Mach).
