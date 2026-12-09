exec(open('itz.py').read().replace("print(","(lambda *a,**k:None)("))
cfg,sim,tbo,tap,orm,orcd,ort=or_coast('Lonestar_2026_Itzamina','ITZAMANA ACCURATE')
print(cfg['id'],cfg['burnout_mass_kg'],cfg['reference_area'],'OR tb',tbo,'tap',tap,len(orm),'OR mach range',orm.min(),orm.max())
tf=tg-tau
tbo_meas=3.4
apf=tg[iap]-tau
sel=(tf>=4.0)&(tf<=apf-1.0)&(Vg>3)
print('flight apogee (GPS Vz<=0)',apf,'sel n',sel.sum(),'mach',mach[sel].min(),mach[sel].max())
rows=binit(mach[sel],cdg[sel],orm,orcd);write_csv('coast_itzamna-lonestar-2026.csv',rows)
print(table_md(rows))
# noise GPS
resV=Vg-Vs;sigV=np.std(resV[sel]);se=slope_se(sigV,ng,dtg);print('sigV',sigV,'slope se',se,'window',ng)
tt=np.arange(5,21.01,1.0);Dn=np.array([Dg[np.argmin(abs(tf-q))] for q in tt]);sec=(Dn[2:]-2*Dn[1:-1]+Dn[:-2])/np.sqrt(6);print('indep scatter GPS D',np.std(sec),np.sqrt(np.mean(sec**2)))
for r in rows:
    if r[2]>=5:
        s=(mach>=r[0])&(mach<r[1])&sel
        print(r[0],'cd noise',round(np.mean(2*M*np.std(sec)/(rho[s]*Vg[s]**2*Aref)),4),'formal',round(np.mean(2*M*se/(rho[s]*Vg[s]**2*Aref)),4))
# IMU axial
Vi=np.interp(tau+tim,tg,Vg);hi=np.interp(tau+tim,tg,hgeo);rhi=A.rho(hi);mi=Vi/A.a(hi)
seli=(tim>=4.0)&(tim<=apf-1.0)&(Vi>3)
cdi=2*M*Di/(rhi*np.maximum(Vi,1)**2*Aref)
rows_i=binit(mi[seli],cdi[seli],orm,orcd);print('IMU axial');print(table_md(rows_i))
# per IMU separately
for nm,ar in [('main',a1),('aux',a2)]:
    s_,_=sg(ar,0.01,1.0);c=2*M*(-s_)/(rhi*np.maximum(Vi,1)**2*Aref);rr=binit(mi[seli],c[seli],orm,orcd)
    print(nm,[ (r[0],round(r[3],3)) for r in rr if r[2]>=5])
print('imu resid sigma',np.std((a-as_)[seli]),'se1s',np.std((a-as_)[seli])*1.5/np.sqrt(nA))
Dis=np.array([Di[np.argmin(abs(tim-q))] for q in tt]);sec_i=(Dis[2:]-2*Dis[1:-1]+Dis[:-2])/np.sqrt(6);print('indep scatter IMU',np.std(sec_i))
print('imu main-aux diff at coast mean',np.mean(((sg(a1,0.01,1.0)[0])-(sg(a2,0.01,1.0)[0]))[seli]))
# path angle from vertical (GPS) & rho
pa=np.degrees(np.arctan2(Hg,Vzg));print('path angle pct',np.percentile(pa[sel],[5,50,95]),'at burnout+0.6',pa[np.argmin(abs(tf-4.0))])
print('rho',rho[np.argmin(abs(tf-4.0))],rho[np.argmin(abs(tf-apf+1))])
print('GPS H median coast',np.median(Hg[sel]))
md=f"""# Coast Cd_eff, itzamna-lonestar-2026 (UTRGV Itzamna, AeroTech M2500T, Lonestar 2026)

## Data
* GPS (primary): https://raw.githubusercontent.com/Lmx154/RL-RocketPy-Notebook/80c9cd6/data/Lonestar_2026_Itzamina/UTRGV%20GPS%20_03-29-2026_08_47_14.csv (local `$LFL_LOGS/itz_gps.csv`): Featherweight GPS, 10 Hz in flight (a few 0.2-0.4 s gaps, linearly interpolated onto a 0.1 s grid), columns UNIXTIME, ALT (ft MSL), HORZV, VERTV (ft/s, integer), Altitude AGL.
* SRAD flight computer log (axial accelerometers, cross-check): https://raw.githubusercontent.com/Lmx154/RL-RocketPy-Notebook/80c9cd6/data/Lonestar_2026_Itzamina/FLGT0023_TRIMMED.CSV (local `$LFL_LOGS/itz_baro.csv`), imu_az_mps2 (IMU 1, saturates at 58.9 m/s2 in boost) and aux_imu_az_mps2 (IMU 2, wider range), ~92 Hz, microsecond clock. The rocket spins (gz 2-3 rad/s in coast).
* Time base: flight time zero = IMU liftoff (aux az > 11 m/s2). GPS clock aligned to it by least squares on the coast D/m curves: GPS UNIXTIME of liftoff = 1774896433.65 (GPS 'Launch detection' flag turns TRUE at 433.6; GPS speed peak at flight time 3.25 s, consistent with burnout). GPS apogee (VERTV <= 0) at flight time {apf:.2f} s.

## Method actually used
* Burnout = 3.4 s (fixture; Blue Raven 'Time to first burnout'; the IMU axial acceleration crosses zero at 3.3-3.4 s). Coast window 4.0 s (burnout + 0.6 s, because the 1.1 s GPS smoother reaches 0.55 s each way) to {apf-1.0:.2f} s (1 s before the GPS apogee). Samples with V < 3 m/s excluded (none). No ejection-charge artefact is in the GPS velocity inside the window.
* GPS vector method: V = sqrt(HORZV^2 + VERTV^2) (ground-relative), dV/dt by Savitzky-Golay over 1.1 s (11 samples, order 2), sin(gamma) = VERTV/V. D/m = -dV/dt - g(h) sin(gamma). Because the flight is strongly tilted (flight-path angle from vertical: 5/50/95 percentile {np.percentile(pa[sel],5):.0f}/{np.percentile(pa[sel],50):.0f}/{np.percentile(pa[sel],95):.0f} deg, 22 deg at 4.0 s) the vertical-only analysis is not used. This is drag along the velocity vector, so it includes induced drag from any angle of attack.
* Atmosphere: pad MSL 1362 ft (415 m; GPS pad ALT 1362.3 ft), pad pressure 97120 Pa, lapse 6.5 K/km, offset so T(pad) = 65.9 F = 291.15 K (ISA at 415 m is 285.5 K, offset +5.6 K; the in-bay temperature at a 66 F morning is less biased than on the hot days). Height = GPS ALT - pad ALT. rho {rho[np.argmin(abs(tf-4.0))]:.3f} at 4.0 s, {rho[np.argmin(abs(tf-apf+1))]:.3f} at the end. Mach = V/sqrt(1.4*287.05*T(h)).
* m = config 5a86e108 burnout_mass_kg 20.765 kg (launch 25.424 kg); A_ref = 0.0190094 m2. OpenRocket: simulation "ITZAMANA ACCURATE", variant wind, thrust==0, t>4.264 s (OpenRocket burns the supplied .eng for 4.26 s, 0.86 s longer than the logged 3.4 s), vz>0, t<22.90 s, {len(orm)} samples, Mach range {orm.min():.2f}-{orm.max():.2f}; 6.7 m/s wind, 285.4 K, 101930 Pa. OpenRocket's coast AoA: 95th percentile 1.5 deg.

## Noise
* GPS: velocity residual about the 1.1 s quadratic sigma {sigV:.2f} m/s (the quantization is 0.30 m/s); formal slope error {se:.2f} m/s2 (D/m); scatter of independent 1 s windows (second difference at 1 s spacing, 5-21 s) {np.std(sec):.2f} m/s2 (use this). Cd_eff noise per 1.1 s window from it: 0.009 (M0.8), 0.014 (M0.65), 0.025 (M0.5), 0.04 (M0.4), 0.07 (M0.3), 0.10 (M0.25), 0.16 (M0.2). The bin means average n/11 independent windows, so the mean errors are smaller by sqrt(n/11) but are still +/-0.02-0.04 below M0.4. The per-bin std in the table includes true Mach variation and this noise.
* IMU: residual sigma {np.std((a-as_)[seli]):.2f} m/s2 per sample (about the 1 s fit), 1 s smoothed random error ~0.06 m/s2, scatter of independent 1 s values {np.std(sec_i):.2f} m/s2. The two IMUs differ by 0.33 m/s2 on average in coast after scaling each to 9.74 m/s2 (g cos(rod angle 6.8 deg)) at the pad, so the scale/bias uncertainty is 2-4 % in D/m.

## Table (GPS velocity vector)
{table_md([r for r in rows if r[2]>0])}
## Cross-check: SRAD axial accelerometer (mean of the two IMUs, each pad-scaled; V from GPS)
D_axial/m = -az (gravity cancels in a free-flight accelerometer). Result: Cd_eff 0.44 (M0.22), 0.47-0.50 (M0.3-0.65), 0.50-0.54 (M0.7-0.9); ratio to OpenRocket 0.75-0.82. Main IMU alone 0.50-0.55, aux IMU alone 0.38-0.53 (the 4 % scale difference between them). Axial values are 5-10 % above the GPS vector values (GPS 0.41-0.50; the GPS velocity is a filtered Doppler solution, probably lagging, and averaged over 1.1 s), so the two methods agree within the 10 % scale uncertainty; the lack of an AoA surplus in the vector result suggests the axis stayed close to the velocity direction in coast (no body attitude logged to verify). Both are 20-30 % below OpenRocket.

## Uncertainty / caveats
* Mass +/-5 %: Cd_eff +/-5 % (the flown mass is unknown; the ork launch mass is 25.4 kg).
* Density +/-3 %: Cd_eff -/+3 %.
* Wind: GPS speed is ground speed; with 15 mph (6.7 m/s) surface wind the air-relative speed differs by up to +/-6.7 m/s, i.e. +/-2-3 % in V at M0.9 (Cd +/-5 %) and +/-10 % at M0.25 (Cd +/-20 %), sign unknown (rocket weathercocked into the wind; launch into wind assumed headwind makes the true air speed higher than the ground speed, so Cd_eff here is an over-estimate in that case).
* Tilt: no attitude log in the shipped data (the fixture gives tilt 38.1 deg at burnout from the Blue Raven summary). The flight-path angle is 22 deg from vertical at 4.0 s and 35 deg median over the coast, reaching 75 deg at the end of the window. If the axis was at 38 deg, the AoA at burnout would be 16 deg and the vector method would include induced drag.
* GPS timing: alignment uncertainty about 0.1 s (<0.005 Mach).
"""
open('coast_itzamna-lonestar-2026.md','w').write(md)
