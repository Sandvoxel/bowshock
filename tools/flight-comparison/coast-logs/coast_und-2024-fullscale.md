# Coast drag from the barometric log: und-2024-fullscale

## Data source

* https://raw.githubusercontent.com/UND-ARC/Nasa-SLI-2024/97bee76/Data/Full%20Scale%20Launch%201/Primary_Data.csv  (local `$LFL_LOGS/f24_P.csv`)
* https://raw.githubusercontent.com/UND-ARC/Nasa-SLI-2024/97bee76/Data/Full%20Scale%20Launch%201/Secondary%20Data.csv  (local `$LFL_LOGS/f24_S.csv`)
* OpenRocket: $LFL_REF/und2024_L1420_Emergency_2024-03-03.json, simulation 'Full-Scale Launch Conditions (3/2/24)' variant 'wind', config d0a22c51 (burnout mass 18.113 kg, launch mass 20.673 kg, reference area 0.01929 m^2). OpenRocket apogee 1523 m, max speed 192 m/s, burnout (last thrust sample) 3.240 s, apogee at 17.89 s.

## Burnout and coast window

The pad burnout time is not logged (motor nominal burn 3.24 s). Burnout is taken from the peak of the Savitzky-Golay-smoothed vertical velocity of the altitude column (first 7 s; fullscale: first 3.4 s, before the transient). 1 s (21-sample) smoothing: P: peak 150.1 m/s at t=3.05 s; S: peak 151.5 m/s at t=3.00 s. 2 s (41-sample): P: peak 132.9 m/s at t=3.35 s; S: peak 133.7 m/s at t=3.35 s. The log time starts at 0 at the logger's trigger (altitude rises from sample 1), not at the burn start; the peak is later than the nominal burn time because the pressure altitude lags (bay pressure, 0.05 s sampling, window smoothing).
The coast starts at the velocity peak + 0.5 s and the WHOLE smoothing window has to lie in the coast (window centre >= peak + 0.5 s + half window). Window centres used: 1 s: P 4.50-16.15 s (n=234); S 4.50-16.25 s (n=236); 2 s: P 4.85-15.65 s (n=216); S 4.85-15.75 s (n=219). End: the last window centre is min(drogue-fire time - 1 s, drogue-fire time - 0.5 s - half window), drogue-fire time from fixture measured.data (primary/secondary), so every window ends at least 0.5 s before the ejection charge (window half-width 0.5 s for 1 s smoothing, 1.0 s for 2 s smoothing); no spike sample enters a window.

1. Log: Time (s), Altitude (ft AGL, pressure altitude zeroed at the pad reading), converted to m. The logged Velocity column is NOT used (differentiated from the same altitude and lagging).
2. Atmosphere: ISA, pad altitude 902 ft MSL (274.9 m) assumed to be the pad pressure altitude (fixture pressure_pa is null), temperature = ISA + constant offset dT so that T(pad) = 43.8 F (6.56 C): dT = -6.66 K. Pressure p(H) is ISA at the pressure altitude H = pad + indicated height. The pressure altitude is converted to geometric height by integrating dz = dh * (T_isa+dT)/T_isa (the 'indicated apogee reads x % off' effect of the fixture note), and density rho = p/(287.05 (T_isa+dT)). Mach = V/sqrt(1.4*287.05*T).
3. Vertical velocity V and vertical acceleration a: local quadratic (Savitzky-Golay, order 2) fit over 21 samples (1.05 s) at every sample (windows overlap: neighbouring samples are not independent; n_indep = n x 0.05 s / window length, per logger), repeated with 41 samples (2.05 s) as the sensitivity run.
4. Specific drag D/m = -(a+g), g = 9.80665 (vertical; tilt unknown: cos(tilt) = 1 assumed). Cd_eff = 2 m (D/m)/(rho V^2 A), m = OpenRocket's burnout mass, A = reference area.
5. Bins 0.05 Mach wide (ge lo, lt hi) on pooled samples of both loggers (where two). Columns: n (samples), mean and std of Cd_eff per sample, sem = std/sqrt(n_indep), wmean = sum(D/m)/sum(rho V^2 A/2m) (drag-weighted, down-weights noisy slow samples), median. OR_cd: mean of OpenRocket's cd over samples with thrust = 0, t > burnout and t < time_to_apogee, in the same Mach bin (OpenRocket's own Mach); ratio = cd_eff_mean/or_cd_mean.
6. Cross-check: trajectory fit (RK4 vertical ODE with drag Cd [constant or Cd(M=0.3)+slope], free initial height and speed, least squares to the geometric height over the coast window), see below.

## Noise

Residual sd of the altitude around the local quadratic fit (1 s window): P 0.25 m; S 0.23 m; quantisation alone (1 ft = 0.30 m, uniform) would be 0.09 m, so the baro trace has 2-3x more noise than the quantisation. Propagated to the 1 s acceleration (white-noise assumption): sigma_a = P 1.33 m/s^2; S 1.24 m/s^2; 2 s window: P 0.46 (this number is inflated by the cubic term of a 2 s window; true ~0.1-0.2); S 0.46 (this number is inflated by the cubic term of a 2 s window; true ~0.1-0.2). 
Primary minus Secondary D/m (1 s, 234 common windows): mean +0.040, sd 2.11 m/s^2, i.e. 1.49 m/s^2 per logger if independent; the two loggers see the same pressure disturbances (correlated), so this is a lower bound of the real noise.
Primary minus Secondary D/m (2 s, 216 common windows): mean +0.001, sd 0.40 m/s^2, i.e. 0.28 m/s^2 per logger if independent; the two loggers see the same pressure disturbances (correlated), so this is a lower bound of the real noise.
Equivalent Cd_eff noise of one window: sigma_a x 2 m/(rho V^2 A): 0.1-0.2 at Mach 0.5, 0.3-0.4 at Mach 0.3, ~1 at Mach 0.15 (grows as 1/V^2): Cd_eff is unresolved below Mach ~0.25 for the 1 s window, and per-bin values there are dominated by noise (negative values occur). Use the bin sem, not just the std.

## Table: 1 s window (bins with n >= 5; the CSV has all bins)

| Mach bin | n | n_indep | Cd_eff mean | std | sem | Cd_eff wmean | median | OR_cd | ratio |
|---|---|---|---|---|---|---|---|---|---|
| 0.00-0.05 | 20 | 2.0 | 0.752 | 8.032 | 5.680 | 1.282 | 1.802 | nan | nan |
| 0.05-0.10 | 69 | 3.3 | -1.145 | 3.156 | 1.741 | -0.733 | -1.271 | 0.532 | -2.15 |
| 0.10-0.15 | 66 | 3.1 | 0.067 | 1.705 | 0.962 | 0.119 | 0.145 | 0.533 | 0.13 |
| 0.15-0.20 | 63 | 3.0 | 0.303 | 1.616 | 0.933 | 0.302 | 0.049 | 0.534 | 0.57 |
| 0.20-0.25 | 56 | 2.7 | 0.750 | 2.714 | 1.662 | 0.764 | 1.433 | 0.537 | 1.40 |
| 0.25-0.30 | 58 | 2.8 | 0.213 | 1.236 | 0.744 | 0.226 | 0.026 | 0.540 | 0.39 |
| 0.30-0.35 | 44 | 2.1 | 0.894 | 1.455 | 1.006 | 0.950 | 1.182 | 0.543 | 1.65 |
| 0.35-0.40 | 50 | 2.4 | 0.288 | 0.663 | 0.430 | 0.271 | 0.131 | 0.547 | 0.53 |
| 0.40-0.45 | 44 | 2.1 | 0.307 | 0.416 | 0.287 | 0.303 | 0.330 | 0.552 | 0.56 |


## Table: 2 s window (sensitivity, same definitions)

| Mach bin | n | n_indep | Cd_eff mean | std | sem | Cd_eff wmean | median | OR_cd | ratio |
|---|---|---|---|---|---|---|---|---|---|
| 0.05-0.10 | 67 | 2.0 | -0.684 | 0.670 | 0.474 | -0.578 | -0.652 | 0.532 | -1.29 |
| 0.10-0.15 | 67 | 2.0 | 0.162 | 0.401 | 0.283 | 0.223 | 0.292 | 0.533 | 0.30 |
| 0.15-0.20 | 62 | 2.0 | 0.442 | 0.326 | 0.231 | 0.463 | 0.464 | 0.534 | 0.83 |
| 0.20-0.25 | 60 | 2.0 | 0.342 | 0.180 | 0.127 | 0.354 | 0.319 | 0.537 | 0.64 |
| 0.25-0.30 | 55 | 2.0 | 0.524 | 0.188 | 0.133 | 0.515 | 0.542 | 0.540 | 0.97 |
| 0.30-0.35 | 45 | 2.0 | 0.647 | 0.292 | 0.206 | 0.669 | 0.774 | 0.543 | 1.19 |
| 0.35-0.40 | 50 | 2.0 | 0.429 | 0.264 | 0.187 | 0.410 | 0.282 | 0.547 | 0.78 |
| 0.40-0.45 | 28 | 2.0 | 0.263 | 0.037 | 0.026 | 0.263 | 0.272 | 0.552 | 0.48 |


## Trajectory fit (whole-coast Cd, cross-check)

Cd constant over the coast (window start 4.0 s, after the burnout pressure transient; M 0.03-0.47): P 0.476, S 0.473; start 4.5/5.0 s: 0.476-0.494; end -1 s: 0.482-0.494; mass x0.95/x1.05: 0.450-0.455 / 0.497-0.500; two-parameter Cd(M=0.3) 0.48-0.53, slope +0.06...+1.5 per Mach (not constrained: depends on the start). OpenRocket mean over the same range 0.537-0.539 (Cd at M=0.3: 0.541). Ratio 0.88-0.92 (mass-nominal).


## Uncertainty (systematic)

* Mass +-5 %: Cd_eff scales linearly with m, +-5 % (the flown mass is unknown; the .ork's burnout mass is the design's). Confirmed by the trajectory fit.
* Density +-3 %: Cd_eff -+3 % (also from the in-bay pad temperature: sun-heated sensor => warmer than the air => lower true density; 1 K = 0.35 % in rho, 0.17 % in Mach; the sensitivity here is also a 1 K ~ 0.35 % shift of Cd_eff).
* Tilt/wind: the log has no tilt. Vertical component only: D/m = (a+g)/cos(tilt) and V_path = V/cos(tilt), so Cd_eff changes by cos(tilt): -3.4 % at 15 deg, -1.5 % at 10 deg, if the vertical D/m and V are used as is; the extra drag from angle of attack (not axial) is included in the measured D/m and not in OpenRocket's cd for a zero-AoA flight (its 'wind' variant partly has it: peak AoA given above). Fixture rod/wind: rod_angle/wind_mph in the fixture's site block.
* Pressure altitude: the conversion to geometric height uses a pad-referenced constant temperature offset; a +-5 K error in the aloft temperature changes the geometric velocity/acceleration by ~+-1.7 % (and Cd_eff by ~ +-2 % with the density).

## Caveats

Fixture: rod angle 0 deg, wind 17 mph (OpenRocket 'wind' variant uses 7.6 m/s and reports a peak angle of attack of 0.28 rad = 16 deg 2 s after the rail); the real flight weathercocked into that wind, so Cd_eff contains the extra drag of the angle of attack the OpenRocket 'wind' variant also contains partly. The baro trace has a pressure transient 3.4-4.0 s right after burnout (altitude steps +57, +47 ft in 0.2 s while the logged velocity dips to 254-267 ft/s, on both loggers identically): excluded, windows start at 4.0 s (centers 4.5 s). The logged altitude then shows +-15 ft/s wobble of the derived velocity (pressure fluctuations in the bay or in-flight dynamics), 3-4x the quantisation noise: the per-bin scatter is real, not just quantisation. The design over-predicts apogee 14 % and peak speed 13 %: the flown mass/fins differ from the .ork by an unrecorded amount (the .ork is dated the day after the flight, with a different fin design). Drag correction for the in-bay temperature 43.8 F (dT = -6.7 K).

