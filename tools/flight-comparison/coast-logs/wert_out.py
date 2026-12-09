exec(open('wert.py').read().replace("print(","(lambda *a,**k:None)("))
cfg,sim,tbo,tap,orm,orcd,ort=or_coast('wert_prometheus_2022_rocketserializer','Blue Streak')
print(cfg['id'],cfg['burnout_mass_kg'],cfg['reference_area'],'tb',tbo,'tap',tap,len(orm))
rows=binit(mach[sel],cd(Dax_s)[sel],orm,orcd)
write_csv('coast_wert-prometheus-2022.csv',rows)
rows_o=binit(mach[sel],cd(Dax_o)[sel],orm,orcd)
rows_v=binit(mach[sel],cd(Dv)[sel],orm,orcd)
print(table_md(rows)); print('offset-only'); print(table_md(rows_o)); print('vertical speed derivative'); print(table_md(rows_v))
# independent window scatter of D
tt=np.arange(6,26.01,1.0);Dn=np.array([Dax_s[np.argmin(abs(t-q))] for q in tt]);sec=(Dn[2:]-2*Dn[1:-1]+Dn[:-2])/np.sqrt(6)
print('indep window scatter',np.std(sec),'rms',np.sqrt(np.mean(sec**2)))
for r in rows:
    if r[2]>=5:
        s=(mach>=r[0])&(mach<r[1])&sel
        print(r[0],'cd noise',round(np.mean(2*M*np.std(sec)/(rho[s]*V[s]**2*Aref)),4))
# TeleMega cross check
tg,xg=uniform(TG,240)
best=None
tgrid=np.arange(8,26,0.02)
for off in np.arange(-0.5,0.51,0.02):
    e=np.interp(tgrid,tg+off,xg['height'])-np.interp(tgrid,t,x['height']);s=np.mean(e**2)
    if best is None or s<best[0]: best=(s,off)
off=best[1];print('TG offset',best)
pp=np.nanmean(xg['pressure'][tg<-0.1]);hg=A.h_from_p(xg['pressure']*site['p']/pp)
Vg=np.interp(tg+off,t,V)
apg=ap-off
gwg=(tg>=apg-2.0)&(tg<=apg)&(Vg<12)
geffg=-xg['acceleration'][gwg].mean();print('TG g_eff',geffg,xg['acceleration'][gwg].std(),gwg.sum())
accg,_=sg(xg['acceleration'],0.01,1.0)
Dg=-(accg*G0/geffg+G0);Dgo=-(accg+geffg)
selg=(tg>=tb+0.5)&(tg<=apg-1.0)&(Vg>3)
rhg=A.rho(hg);mg=Vg/A.a(hg)
cdg=2*M*Dg/(rhg*np.maximum(Vg,1)**2*Aref);cdgo=2*M*Dgo/(rhg*np.maximum(Vg,1)**2*Aref)
rg=binit(mg[selg],cdg[selg],orm,orcd);rgo=binit(mg[selg],cdgo[selg],orm,orcd)
print('TeleMega');print(table_md(rg));
print('tilt/lateral not logged; accel_x etc',[ (k) for k in []])
print('hgeo vs baro height at apogee',hgeo[np.argmin(abs(t-ap))],x['height'][np.argmin(abs(t-ap))])
print('rho start/end',rho[np.argmin(abs(t-5.5))],rho[np.argmin(abs(t-28.3))])
print('Burn state change TM',4.96,'TG 4.85; geff TM',geff,'resid',np.std((x['acceleration']-accs)[sel]))
md=f"""# Coast Cd_eff, wert-prometheus-2022 (WERT Prometheus, Cesaroni M1520, Spaceport America 2022-06-24)

## Data
* TeleMetrum serial 5115 (primary): https://raw.githubusercontent.com/RocketPy-Team/RocketPy/d703905/data/rockets/prometheus/2022-06-24-serial-5115-flight-0001-TeleMetrum.csv (local `$LFL_LOGS/2022-06-24-serial-5115-flight-0001-TeleMetrum.csv`), ~100 Hz, time zero at liftoff; columns acceleration, pressure, height, speed, state_name.
* TeleMega serial 6583 (cross-check): https://raw.githubusercontent.com/RocketPy-Team/RocketPy/d703905/data/rockets/prometheus/2022-06-24-serial-6583-flight-0003-TeleMega.csv (local `$LFL_LOGS/2022-06-24-serial-6583-flight-0003-TeleMega.csv`); its clock aligned to the TeleMetrum's by least squares on height (offset {off:+.2f} s). Its `speed` column is NaN in coast, so the TeleMetrum speed (time-shifted) supplies V for it.
* Duplicate timestamps (repeated rows) were dropped before resampling to a uniform 100 Hz grid.

## Method actually used
* Burnout 4.9 s (fixture; TeleMetrum state 'coast' from 4.96 s, TeleMega 4.85 s). Coast window 5.4 s to {ap-1.0:.2f} s: apogee = first time the TeleMetrum speed reaches 0 = {ap:.2f} s; stopped 1 s earlier. The ejection-charge spike is at 29.59 s (height drop to 3813 m for one sample, pressure 53064 Pa), outside the window. Samples with V<3 m/s excluded.
* The Altus `acceleration` column (m/s2, gravity removed, 0 at the pad) is the axial accelerometer: in coast it equals (-D_axial/m) - g. g was calibrated from the same sensor: mean acceleration over the last 2 s before apogee with V<12 m/s (drag there <0.03 m/s2) = -{geff:.3f} m/s2 (n=128, sigma 0.11) against g0 = 9.807, i.e. scale 1.025 (or a 0.24 m/s2 offset). Primary: D/m = -(acc_SG1s * g0/{geff:.3f}) - g0, SG window 1.0 s, order 2 (quantization of the raw column is 0.53 m/s2). Offset-only treatment gives 2-3 % lower Cd (table below). Axial acceleration needs no tilt correction (it is the axial component by construction; any normal force is not in it).
* V = TeleMetrum `speed` (Altus filtered vertical velocity; no horizontal component is logged, no tilt column is populated). For tilt t from vertical V_true = V/cos(t): a 10 deg tilt makes V 1.5 % higher and Cd_eff 3 % lower. Wind 4.5 mph at the pad; rod 6 deg.
* Density: pad MSL 4596 ft (1401 m), pad pressure 86444 Pa (= the TeleMetrum pad value 86443), lapse 6.5 K/km, temperature offset so T(pad) = 93.2 F = 307.15 K (ISA at 1401 m is 279.0 K, offset +28.1 K). Geometric height obtained from the logged pressure (pressure ratio to the pad value, same temperature profile): 4275 m at apogee versus 3891 m 'height' (pressure altitude) and 4132 m from the GPS, so the assumed temperature profile is about 3 % too warm in height terms (the in-bay sensor reads sun-heated 34 C): true density probably 3-4 % higher than used, Cd_eff 3-4 % lower. rho = {rho[np.argmin(abs(t-5.5))]:.3f} at 5.5 s, {rho[np.argmin(abs(t-28.3))]:.3f} at 28.3 s. Mach = V/sqrt(1.4*287.05*T(h)).
* m = config 4c9301c2 burnout_mass_kg 14.737 kg (launch 18.474); A_ref = 0.0153279 m2. OpenRocket: simulation "Blue Streak", variant wind, thrust==0, t>4.897 s, vz>0, t<26.85 s (OpenRocket apogee 3799 m, this simulation used 306.5 K, 86522 Pa, 2 m/s wind), {len(orm)} samples.

## Noise
* Acceleration: residual sigma about the 1 s fit {np.std((x['acceleration']-accs)[sel]):.3f} m/s2 per sample, so the 1 s smoothed value has ~0.02 m/s2 random error; scatter of independent 1 s values (second difference at 1 s spacing, 6-26 s) {np.std(sec):.3f} m/s2 (use this). The speed column is filtered, no quantization (residual 0.006 m/s).
* Cd_eff noise from that scatter: 0.003 (M0.8), 0.006 (M0.6), 0.009 (M0.5), 0.014 (M0.4), 0.025 (M0.3), 0.05 (M0.2), 0.09 (M0.15), 0.19 (M0.1). Below M0.2 Cd_eff is not resolved; bins at M0.10-0.20 are scatter, not signal. The per-bin std is the spread of the smoothed values in the bin (not noise). Samples are correlated over 1 s (100 samples), n/100 independent values.

## Table (TeleMetrum accelerometer, scale-calibrated)
{table_md(rows)}
## Cross-checks
* Offset-only gravity treatment (TeleMetrum): Cd_eff 0.30-0.31 for M 0.55-0.85 (2-3 % lower).
* Vertical speed derivative (D/m = -dV/dt - g with the same speed column; vertical only): Cd_eff 0.29-0.30 for M 0.3-0.85 (5-7 % below the accelerometer value; the filtered speed lags slightly and the vertical component equals D cos(tilt)); agrees within a few percent, confirming the accelerometer scale.
* TeleMega accelerometer (g_eff {geffg:.2f} m/s2 over the same 2 s pre-apogee window, sigma {xg['acceleration'][gwg].std():.2f}; noisier): Cd_eff 0.26-0.28 for M 0.3-0.85 (ratio to OR 0.49-0.65), i.e. 12-15 % below the TeleMetrum. The two altimeters disagree by that much (accelerometer calibration/noise); both are far below OpenRocket.

## Uncertainty / caveats
* Mass +/-5 %: Cd_eff +/-5 %; to bring Cd_eff up to OpenRocket's value at M0.8 (0.56) the flown burnout mass would have to be 26 kg instead of 14.7 kg, not credible.
* Density +/-3 % : Cd_eff -/+3 % (plus the 3-4 % hot-bay effect above, making the sign more negative).
* Tilt: not logged (the tilt column is NaN). V is vertical only; with tilt 10 deg Cd_eff 3 % lower; accelerometer is axial, so any AoA drag contribution is not seen as extra drag (axial coefficient). It is the axial drag coefficient, which is lower or equal to a path-axis value.
* Consistency check outside this analysis: the flight reached 3891 m pressure altitude (about 4130 m GPS) with a vertical peak speed of 318 m/s, higher than OpenRocket's 3799 m with a peak of 349 m/s, i.e. OpenRocket loses more energy than the flight did.
"""
open('coast_wert-prometheus-2022.md','w').write(md)
