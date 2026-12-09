exec(open('hyp.py').read().split("print('---- baro")[0].replace("print(","(lambda *a,**k:None)("))
import numpy as np
cfg,sim,tbo,tap,orm,orcd,ort=or_coast('hyperion_II_v3','LC M2505 2024-08-29-0900')
sel2=(t>=tb+0.5)&(t<=ap-1.0)&(V>3)
rows=binit(mach[sel2],cd_t[sel2],orm,orcd)
write_csv('coast_hyperion-ii.csv',rows)
# TM accel cross-check
rows_tm=binit(mach_tm[selm],cd_ax[selm],orm,orcd)
# noise numbers
w=sel2&(t<=21)
Dtrend,_=sg(D,dt,5.0)
scat=np.std((D-Dtrend)[w])
print('scatter D/m vs 5 s trend (t<=21)',scat,'formal se',se)
print('tilt/path coast pct', np.percentile(tilt[w],[5,50,95]),np.percentile(pathang[w],[5,50,95]))
print('wind: horizontal speed coast med',np.median(np.hypot(dr,cr)[w]))
print(table_md(rows)); print(table_md(rows_tm))
print('OR:',cfg['id'],cfg['burnout_mass_kg'],'tb',tbo,'tap',tap,'n OR',len(orm))
print('n eff', sel2.sum()*dt/1.0)
# D at samples three ways
import numpy as np
# independent-window scatter: D at 1 s spacing from 5..20 s
tt=np.arange(5,20.01,1.0); Dn=np.array([D[np.argmin(abs(t-x))] for x in tt])
sec=(Dn[2:]-2*Dn[1:-1]+Dn[:-2])/np.sqrt(6)
print('D/m indep-window 2nd-diff scatter',np.std(sec),'rms',np.sqrt(np.mean(sec**2)))
# cd noise per bin
mm=mach[sel2];
for r in rows:
    if r[2]>=5:
        s=(mach>=r[0])&(mach<r[1])&sel2
        cn=np.mean(2*M*se/(rho[s]*V[s]**2*Aref)); print(r[0],'cd noise (formal)',round(cn,4), 'cd noise (scatter)',round(np.mean(2*M*np.std(sec)/(rho[s]*V[s]**2*Aref)),4))
# offset-only TM
Dax_off=-(accs+geff); cd_off=2*M*Dax_off/(rho_tm*np.maximum(Vtm,1)**2*Aref)
rows_off=binit(mach_tm[selm],cd_off[selm],orm,orcd); print(table_md(rows_off))
print('rho at coast start/end',rho[np.argmin(abs(t-3.5))],rho[np.argmin(abs(t-23))],'hgeo',hgeo[np.argmin(abs(t-3.5))],hgeo[np.argmin(abs(t-23))])
print('hgeo vs ia at apogee', hgeo[np.argmin(abs(t-24))], ia[np.argmin(abs(t-24))])
md=f"""# Coast Cd_eff, hyperion-ii (WERT Hyperion-II, Cesaroni M2505, 2025-08-21)

## Data
* Blue Raven (primary): https://raw.githubusercontent.com/werocketry/Hyperion-II/efda132/flight-data/2025-08-21_primary_blueraven_lr.csv (local `$LFL_LOGS/hyp_br.csv`), 50 Hz, Flight_Time_(s) zero at liftoff (as in measured.data).
* TeleMega (cross-check only): https://raw.githubusercontent.com/werocketry/Hyperion-II/efda132/flight-data/2025-08-21_redundant_telemega.csv (local `$LFL_LOGS/hyp_tm.csv`), ~100 Hz; its clock aligned to the Blue Raven's by least squares on height (offset {off:+.2f} s).

## Method actually used
* Burnout = 3.0 s (fixture burnout_s; Blue Raven Burnout_Coast flag 3.00 s). Coast window = 3.5 s to 23.0 s (Velocity_Up crosses 0 at {ap:.2f} s; stopped 1 s before). No ejection spikes in the Blue Raven velocity inside the window.
* V = sqrt(Velocity_Up^2+Velocity_DR^2+Velocity_CR^2) (log in ft/s, integer resolution = 0.30 m/s; inertial/ground-relative, no wind correction). dV/dt = Savitzky-Golay, window 1.0 s (51 samples), order 2. sin(gamma) = Velocity_Up/V. D/m = -dV/dt - g(h) sin(gamma), g(h) with the 1/r^2 factor. (This is the drag along the velocity vector, so it contains induced drag from any angle of attack.)
* Height for the density: Blue Raven Inertial_Altitude (AGL, ft->m). The barometric altitude lags by 200-600 ft in boost/early coast (inertial 2415 ft vs baro 1802 ft at 4.08 s), so baro-derived h, p and its derivatives were not used. Inertial apogee 9553 ft vs GPS 9646 ft (TeleMega), i.e. inertial under-reads by about 1 %.
* Atmosphere: pad MSL 1207 ft (368 m), pad pressure 97790 Pa (site.pressure_pa), lapse 6.5 K/km, temperature offset so T(pad)=94.2 F=307.7 K (ISA at 368 m is 285.8 K, so offset +21.9 K; this is an in-bay sensor on a sunny day: the real air was probably a few K cooler, 3.7 K cooler = +1.2 % density = -1.2 % Cd). rho at coast start {rho[np.argmin(abs(t-3.5))]:.3f}, at 23 s {rho[np.argmin(abs(t-23))]:.3f} kg/m3. Mach = V/sqrt(1.4*287.05*T(h)).
* m = config 4e08b4ad burnout_mass_kg 18.607 kg; A_ref = 0.015394 m2. OpenRocket: simulation "LC M2505 2024-08-29-0900", variant wind, thrust==0, t>3.0 s, vz>0, t<{tap:.1f} s (apogee), {len(orm)} samples at 0.05 s, own ISA atmosphere (288 K at 295 m, not the hot day), design mass.

## Noise
* Velocity quantization 1 ft/s gives residual sigma_V = {sigV:.3f} m/s about the 1 s quadratic. Formal standard error of the 1 s slope: {se:.3f} m/s2 (D/m). Independent 1 s windows (second difference of D/m at 1 s spacing, t=5..20 s): scatter {np.std(sec):.3f} m/s2. Use the larger one.
* In Cd_eff that is (scatter figure) 0.004 at M0.7, 0.007 at M0.5, 0.012 at M0.4, 0.021 at M0.3, 0.047 at M0.2, 0.08 at M0.17, 0.16 at M0.12, >0.4 below M0.1. Cd_eff bins below M0.2 are not resolved (D/m < 1 m/s2). The per-bin std in the table is the spread of smoothed values inside the bin (not noise); samples inside one bin are correlated over the 1 s smoothing window (50 samples = 1 s), so the number of independent values is about n/50.

## Table (Blue Raven vector method)
{table_md(rows)}
Bins above 0.75 contain no coast data (peak speed is at burnout).

## Cross-check: TeleMega axial accelerometer
The TeleMega 'acceleration' column (AltOS, gravity-removed, pad = 0) was used as D_axial/m = -acc*(g0/g_eff) - g0, where g_eff = {geff:.2f} m/s2 is the free-fall value measured by the same accelerometer over t=21.5-24.0 s while V<20 m/s (the accelerometer reads {geff:.2f} instead of 9.81, an 11.7 % scale/offset error; raw sample noise 1.5 m/s2 per sample, 1 s SG: 0.15 m/s2). Result: axial Cd about 0.29-0.34 for M 0.2-0.7 (ratio to OpenRocket 0.63-0.69), i.e. 15-25 % below the vector method. If the 11.7 % is treated as an offset rather than a scale, axial Cd is 0.32-0.38 (ratio 0.69-0.74). So the accelerometer calibration is uncertain at the 10 % level and the two methods bracket 0.30-0.40; the BR vector value (0.40) is the primary because it needs no accelerometer scale. The vector method returns higher drag than the axial one by 15-20 %; a sustained axis-to-velocity angle would do that (see tilt).

## Uncertainty / caveats
* Mass +/-5 %: Cd_eff scales linearly, +/-5 % (the flown mass is unknown; the .ork's launch mass for the M2505 config is 22.03 kg).
* Density +/-3 %: Cd_eff -/+3 % (temperature in-bay, pressure scaling, hot day).
* Wind/ground speed: the velocity is inertial (ground-relative); with about 3-6 m/s of wind the air-relative speed differs by up to a few % at V<100 m/s, little at V>150 m/s. Median horizontal ground speed in coast {np.median(np.hypot(dr,cr)[w]):.1f} m/s.
* Tilt: Blue Raven Tilt_Angle in the coast window: 5/50/95 percentile {np.percentile(tilt[w],5):.1f}/{np.percentile(tilt[w],50):.1f}/{np.percentile(tilt[w],95):.1f} deg (8.6 deg at burnout, rising to 40 deg at 20 s and 75 deg at 23 s), while the velocity-vector flight-path angle from vertical is {np.percentile(pathang[w],5):.1f}/{np.percentile(pathang[w],50):.1f}/{np.percentile(pathang[w],95):.1f} deg. If the logged tilt is real (it is gyro-integrated and may drift; it cannot be checked here), the axis-to-velocity angle reaches 10-20 deg and Cd_eff here includes the extra drag from that angle of attack, so it is an upper bound on the axial zero-AoA drag. The TeleMega axial-accelerometer value (lower by 15-25 %) is consistent with that.
* Rocket spin/roll and the stored OpenRocket sim being the L=M2505 hot-day design are not corrected.
"""
open('coast_hyperion-ii.md','w').write(md)
