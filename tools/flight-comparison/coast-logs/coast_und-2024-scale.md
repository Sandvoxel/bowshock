# Coast drag from the barometric log: und-2024-scale

## Data source

* https://raw.githubusercontent.com/UND-ARC/Nasa-SLI-2024/97bee76/Data/Scale/Scale_Stratologger.csv  (local `$LFL_LOGS/s24.csv`)
* OpenRocket: $LFL_REF/und2024_scale_post_analysis_new_motor.json, simulation '5 foot rail, H182R' variant 'wind', config 56fb0929 (burnout mass 2.691 kg, launch mass 2.806 kg, reference area 0.00482 m^2). OpenRocket apogee 229 m, max speed 65 m/s, burnout (last thrust sample) 1.235 s, apogee at 7.33 s.

## Burnout and coast window

The pad burnout time is not logged (motor nominal burn 1.2 s). Burnout is taken from the peak of the Savitzky-Golay-smoothed vertical velocity of the altitude column (first 7 s; fullscale: first 3.4 s, before the transient). 1 s (21-sample) smoothing: P: peak 57.1 m/s at t=1.40 s. 2 s (41-sample): P: peak 53.7 m/s at t=1.65 s. The log time starts at 0 at the logger's trigger (altitude rises from sample 1), not at the burn start; the peak is later than the nominal burn time because the pressure altitude lags (bay pressure, 0.05 s sampling, window smoothing).
The coast starts at the velocity peak + 0.5 s and the WHOLE smoothing window has to lie in the coast (window centre >= peak + 0.5 s + half window). Window centres used: 1 s: P 2.40-6.10 s (n=75); 2 s: P 3.15-5.60 s (n=50). End: the last window centre is min(drogue-fire time - 1 s, drogue-fire time - 0.5 s - half window), drogue-fire time from fixture measured.data (primary/secondary), so every window ends at least 0.5 s before the ejection charge (window half-width 0.5 s for 1 s smoothing, 1.0 s for 2 s smoothing); no spike sample enters a window.

1. Log: Time (s), Altitude (ft AGL, pressure altitude zeroed at the pad reading), converted to m. The logged Velocity column is NOT used (differentiated from the same altitude and lagging).
2. Atmosphere: ISA, pad altitude 730 ft MSL (222.5 m) assumed to be the pad pressure altitude (fixture pressure_pa is null), temperature = ISA + constant offset dT so that T(pad) = 34.7 F (1.50 C): dT = -12.05 K. Pressure p(H) is ISA at the pressure altitude H = pad + indicated height. The pressure altitude is converted to geometric height by integrating dz = dh * (T_isa+dT)/T_isa (the 'indicated apogee reads x % off' effect of the fixture note), and density rho = p/(287.05 (T_isa+dT)). Mach = V/sqrt(1.4*287.05*T).
3. Vertical velocity V and vertical acceleration a: local quadratic (Savitzky-Golay, order 2) fit over 21 samples (1.05 s) at every sample (windows overlap: neighbouring samples are not independent; n_indep = n x 0.05 s / window length, per logger), repeated with 41 samples (2.05 s) as the sensitivity run.
4. Specific drag D/m = -(a+g), g = 9.80665 (vertical; tilt unknown: cos(tilt) = 1 assumed). Cd_eff = 2 m (D/m)/(rho V^2 A), m = OpenRocket's burnout mass, A = reference area.
5. Bins 0.05 Mach wide (ge lo, lt hi) on pooled samples of both loggers (where two). Columns: n (samples), mean and std of Cd_eff per sample, sem = std/sqrt(n_indep), wmean = sum(D/m)/sum(rho V^2 A/2m) (drag-weighted, down-weights noisy slow samples), median. OR_cd: mean of OpenRocket's cd over samples with thrust = 0, t > burnout and t < time_to_apogee, in the same Mach bin (OpenRocket's own Mach); ratio = cd_eff_mean/or_cd_mean.
6. Cross-check: trajectory fit (RK4 vertical ODE with drag Cd [constant or Cd(M=0.3)+slope], free initial height and speed, least squares to the geometric height over the coast window), see below.

## Noise

Residual sd of the altitude around the local quadratic fit (1 s window): P 0.14 m; quantisation alone (1 ft = 0.30 m, uniform) would be 0.09 m, so the baro trace has 2-3x more noise than the quantisation. Propagated to the 1 s acceleration (white-noise assumption): sigma_a = P 0.76 m/s^2; 2 s window: P 0.14 (this number is inflated by the cubic term of a 2 s window; true ~0.1-0.2). 
Equivalent Cd_eff noise of one window: sigma_a x 2 m/(rho V^2 A): 0.1-0.2 at Mach 0.5, 0.3-0.4 at Mach 0.3, ~1 at Mach 0.15 (grows as 1/V^2): Cd_eff is unresolved below Mach ~0.25 for the 1 s window, and per-bin values there are dominated by noise (negative values occur). Use the bin sem, not just the std.

## Table: 1 s window (bins with n >= 5; the CSV has all bins)

| Mach bin | n | n_indep | Cd_eff mean | std | sem | Cd_eff wmean | median | OR_cd | ratio |
|---|---|---|---|---|---|---|---|---|---|
| 0.00-0.05 | 13 | 1.0 | -1.374 | 2.469 | 2.469 | -1.651 | -1.757 | 0.573 | -2.40 |
| 0.05-0.10 | 32 | 1.5 | 0.938 | 1.217 | 0.986 | 0.932 | 0.828 | 0.569 | 1.65 |
| 0.10-0.15 | 30 | 1.4 | -0.048 | 0.914 | 0.764 | 0.063 | -0.089 | 0.570 | -0.08 |


## Table: 2 s window (sensitivity, same definitions)

| Mach bin | n | n_indep | Cd_eff mean | std | sem | Cd_eff wmean | median | OR_cd | ratio |
|---|---|---|---|---|---|---|---|---|---|
| 0.05-0.10 | 33 | 1.0 | 0.561 | 0.468 | 0.468 | 0.574 | 0.656 | 0.569 | 0.99 |
| 0.10-0.15 | 15 | 1.0 | -0.147 | 0.152 | 0.152 | -0.132 | -0.181 | 0.570 | -0.26 |


## Trajectory fit (whole-coast Cd, cross-check)

Cd constant over the coast (window 1.9-6.1 s, M 0.03-0.16, one logger): 0.240 (formal +-0.024, not trustworthy); window start 2.4 s: 0.239, start 2.9 s: 0.357, end 5.1 s: 0.153, start 2.4 + end 5.1: 0.041; mass x0.95/x1.05: 0.228 / 0.252. OpenRocket Cd 0.570 over the same range (0.573 at M=0.3). The fitted Cd moves from 0.04 to 0.36 with the window: weakly resolved, consistently below OpenRocket's 0.57 but no number is better than 'about 0.1-0.4'. The two-parameter (Cd, slope) fit is degenerate and is not used.


## Uncertainty (systematic)

* Mass +-5 %: Cd_eff scales linearly with m, +-5 % (the flown mass is unknown; the .ork's burnout mass is the design's). Confirmed by the trajectory fit.
* Density +-3 %: Cd_eff -+3 % (also from the in-bay pad temperature: sun-heated sensor => warmer than the air => lower true density; 1 K = 0.35 % in rho, 0.17 % in Mach; the sensitivity here is also a 1 K ~ 0.35 % shift of Cd_eff).
* Tilt/wind: the log has no tilt. Vertical component only: D/m = (a+g)/cos(tilt) and V_path = V/cos(tilt), so Cd_eff changes by cos(tilt): -3.4 % at 15 deg, -1.5 % at 10 deg, if the vertical D/m and V are used as is; the extra drag from angle of attack (not axial) is included in the measured D/m and not in OpenRocket's cd for a zero-AoA flight (its 'wind' variant partly has it: peak AoA given above). Fixture rod/wind: rod_angle/wind_mph in the fixture's site block.
* Pressure altitude: the conversion to geometric height uses a pad-referenced constant temperature offset; a +-5 K error in the aloft temperature changes the geometric velocity/acceleration by ~+-1.7 % (and Cd_eff by ~ +-2 % with the density).

## Caveats

Dropped as a per-bin measurement: the Mach range of the whole coast is 0.03-0.16, the specific drag D/m peaks at 2.7 m/s^2 and falls below 0.5 m/s^2 for the last half of the coast, while the 1 s window noise in the second derivative is 0.76 m/s^2 (0.13 m/s^2 at 2 s): per-bin Cd_eff are -1.4, 0.94, -0.05 with sems of 1-2.5 (unresolved). Only the whole-coast trajectory fit gives a number, and it is window-dependent (0.04-0.36 against OpenRocket 0.57). Wind 9 mph, rod 5 ft (the OpenRocket 'wind' variant reports a 0.30 rad peak angle of attack 2 s after the rail); no tilt logged. One logger only (no cross-check). Day cold: in-bay 34.7 F (dT = -12 K).

