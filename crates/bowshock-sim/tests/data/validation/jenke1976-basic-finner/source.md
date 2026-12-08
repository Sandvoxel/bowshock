# Jenke 1976 (AEDC-TR-76-58): Basic Finner, free-spin roll damping and static stability, Mach 0.22 and 2.49

**Split:** training

## Registry notes

* **Report:** L. M. Jenke, AEDC-TR-76-58 (ARO-VKF-TR-76-13), DTIC ADA027027, July 1976. Wind-tunnel data (VKF Tunnel A, high-alpha roll-damping mechanism: strut and balance, free-spin model on ball bearings behind it). The report has no tables: every value is read from a plotted figure by the digitiser (raw.csv). This folder is the Basic Finner (the other model of the report, the Modified Basic Finner, is `jenke1976-modified-finner`).
* **Finned**, Mach range of the scored rows 0.22 to 2.49. Quantities: `Clp` (alpha = 0, M0.22 and 2.49), `CNa` (M2.49), `Xcp_cal` (M2.49, alpha 5 and 10 deg), `CD0` (reference only). 5 scored rows, 2 reference rows.
* **`Clp`**: the free-spin damping `dCl/d(pd/2V)` per radian, Cl = roll moment/(q A d), `A = pi d^2/4`, alpha = 0 rows of Fig. 9a/9b. The report's technique is a fit of the roll equation of motion on a spin-up (canted fins) or spin-down (delta = 0) run, so the model of the registry (delta = 0) is compared with: M2.49, the delta = 2.5 deg spin-up ring symbols (the delta = 0 spin-down squares fall on them within the marker size; Regan's delta = 0 point (NAVORD 6652) sits 1.5 lower, -16); M0.22, only the delta = 5 deg set was run, so the row is a canted-fin damping. **Judgement:** the damping (the slope against `pd/2V`) is kept scored for both because the cant changes the roll forcing, not to first order the damping (cos(cant) on the fin lift slope, <0.5 % for 5 deg); tagged `cant=` so a reader can drop the M0.22 row (low Re_d = 1.05e5, laminar, which the fully turbulent build-up does not model).
* **`CNa`**: the digitiser's secant of CN between -5 and +5 deg at M2.49 (CN(5) = 0.80, CN(-5) = -0.87, `9.6` per rad on `pi d^2/4`); the model's secant with `CN(0) = 0` is evaluated at `alpha_deg = 5` (the secant over -5..5 equals the 0..5 one for the data's own symmetric points). CN(0) = +0.08 in the data (a zero offset, kept in raw.csv). **No M0.22 CNa/Xcp**: the CN markers at M0.22 lie under the M2.49 ones and the minimum-load balance uncertainty at M0.22 is +-0.64 in CN, +-0.70 in Cm (q = 0.24 psi): the digitiser left them out and so do I.
* **`Xcp_cal`**: `6.1 - Cm/CN` calibers (moment point Xp = 6.1 cal, printed on Fig. 2 note 3) from the raw CN and Cm at alpha = 5 and 10 deg (7.2 at both; the slope ratio Cma/CNa gives 7.26). Two rows, one per alpha, evaluated at that alpha (not the digitiser's mean row); `u_stated` is the propagation of the digitised CN (+-0.1) and Cm (+-0.12/0.15) errors; the floor 0.1 cal applies to the larger of the two.
* **`CD0`**: CAT, total axial force including the base, at alpha = 0 (it is `CD0`, not `CA_nobase`: no base pressure was measured, no base correction applied). Both rows are `use=reference`: M0.22 exists only with the delta = 5 deg fins (cant adds induced drag, balance +-0.10) and the M2.49 value (0.35) is the mean of two overlapping series (delta = 0 and 2.5) that I could not separate in the binarised figure (about 0.32 and 0.375 at alpha = 0, see the digitiser's note); the base of the real model is also behind the bearing adapter and strut, whose effect on base pressure is not known. A reader who can identify the delta = 0 series may promote it.
* **`reynolds`**: per metre from `Re_d` (per diameter, `d = 1.8 in = 0.04572 m`): 1.05e5 -> 2.30e6, 1.86e5 -> 4.07e6 (checks with the printed 0.70e6 and 1.24e6 per foot).
* **Uncertainty:** the report's own 95 % bands are in `source.md` (Clp +-4.2 % at M0.22, +-2 % at M2.49; CN +-0.09, Cm +-0.12 min load at M2.49) and the digitiser's column (about 0.5 on Clp) adds the reading error; the written value is the larger of that and the registry floors (5 % of Clp, 3 % of CNa, 0.1 cal of Xcp, 0.005 of CD0); the stated value is in each row as `u_stated`.
* **Geometry gaps:** the free-spin bearing adapter, balance and strut/sting behind the base (the base is an annulus around them, not specified); the spin-jet tubes (no effect per the report); the 2.5 and 5 deg canted fin sets (only delta = 0 is built; the rows measured with canted sets are tagged); the 0.002 d edge radius (the fin section is `square`: parallel sides with blunt edges, justified in `geometry.toml`).
* **Checked against the PDF page images** (rendered at 2.2x): Clp(alpha=0) at M0.22 (-17.5 to -17.9 in Fig. 9a) and M2.49 (-17.4 in Fig. 9b), the Fig. 18a CN/Cm values at alpha = 5 and 10, and the CAT values (M0.22: 0.53 at alpha = 0, 0.56 peak at -3; M2.49: two series at 0.32 and 0.375). The digitiser's note that the lower M2.49 series is the delta = 0 one is not verifiable (the markers are merged blobs); I made no use of it.
* **Suspicious, noted:** the M0.22 Cm values (-1.8 at alpha 5 against -0.9 at M2.49 for the same CN markers) would give a centre of pressure near 8.4 cal if CN equals the M2.49 value (the markers coincide), but with the +-0.64/0.70 balance uncertainty in CN and Cm that is not scored.


## Split assignment

Report DTIC ADA027027; the Basic Finner is a training vehicle (rule 3, same vehicle). Assigned by the rule of `docs/validation.md` from the category and the report number alone, before the model was run on this configuration.

---

## Original source notes of the digitiser (verbatim)

# Source
**L. M. Jenke**, "Experimental Roll-Damping, Magnus, and Static-Stability Characteristics of Two Slender Missile Configurations at High Angles of Attack (0 to 90 deg) and Mach Numbers 0.2 Through 2.5", AEDC-TR-76-58 (ARO-VKF-TR-76-13), Arnold Engineering Development Center, Air Force Systems Command (von Karman Gas Dynamics Facility; PWT Tunnel 4T for M 0.6-1.3), July 1976, for AFFDL (monitor R. C. Nelson). DTIC ADA027027 / NTIS AD-A027 027.
URL: https://apps.dtic.mil/sti/tr/pdf/ADA027027.pdf (archive: https://archive.org/details/DTIC_ADA027027). Local PDF /tmp/aero-data/_pdf/DTIC_ADA027027.pdf. PDF page = printed page + 4.

## Data used (Basic Finner, tests at M 0.22 and 2.5 only)
All data are PLOTS (no data tables in the report). Digitised from PDF page renders (pypdfium2, scale 5-10, images are binarised photocopies), gridlines located automatically and used as calibration, converted linearly, overlays checked against the gridlines.

| Data | Figure | PDF page (printed) | Points |
|---|---|---|---|
| Clp, Cl0 vs alpha, M0.22 (Re_d 1.05e5, delta 5 deg spin-up) | Fig 9a | 42 (38) | 6 Clp + 4 Cl0 |
| Clp, Cl0 vs alpha, M2.49 (Re_d 1.86e5, delta 2.5 spin-up / 0 spin-down) | Fig 9b | 43 (39) | 7 Clp + 3 Cl0 |
| CN, Cm vs alpha, M2.49 and M0.22 | Fig 18a | 91 (87) | 4 CN + 4 Cm (M2.49), 4 Cm (M0.22); derived CNa, Cma, Xcp |
| CAT (total axial force) vs alpha | Fig 20a | 95 (91) | 1 value per Mach at alpha=0 |
Geometry: Fig 2 (PDF 25), Nomenclature (PDF 114-116), Section 2.1.
Not transcribed: Magnus Cy_p-alpha, Cn_p-alpha (Fig 14, 15), directional stability Cy, Cn (Fig 19), Reynolds/support effects beyond what is noted (only values at alpha=0..10 deg were needed; Magnus terms ~0 at small alpha at M2.5 and erratic at M0.22). Rows for alpha>10 deg (except Clp at 20 deg, M2.49) were not digitised.

## Number of rows: 38 (Clp 13, Cl0_cant 7, CN 4, Cm 8, CNa 1, Cma 2, Xcp 1, CA 2)

## Digitising error
Pixel centre of markers read to ~+-0.1 gridline interval. Clp: +-0.3-0.5 (about 2 % of value) added to the report uncertainty; CN +-0.1; Cm +-0.12-0.2; CAT +-0.03 (markers overlap heavily). The uncertainty column is a combined 1-sigma-ish figure (digitising + report precision; the report quotes 95 % bands, so the stated numbers are conservative).

## Test facility, conditions, accuracy (report Sections 2-4)
- Free-spin roll-damping technique (spin-up for canted fins, spin-down for delta=0), high-alpha missile roll-damping mechanism (strut with sting prebend, 6-comp balance, 3 ball bearings, brake). Roll equation of motion fitted to ~200 roll-position/time points (Eq. 2-4); bearing tare from vacuum runs. WIND TUNNEL tests.
- M0.22: VKF Tunnel A (40 x 40 in) run subsonically (throat open, diffuser closed), p0 = 7.40 psia, T0 = 569 R, q = 0.24 psi, V = 254 ft/s, Re = 0.70e6 per ft, Re_d = 1.05e5. M2.49/2.50: Tunnel A supersonic: p0 6.50 psia, q = 1.66 psi, V 1929 ft/s, Re = 1.24e6 /ft, Re_d = 1.86e5; and p0 20.80 psia, q 5.33 psi, Re 3.98e6/ft, Re_d 5.97e5. Angle of attack -5 to 83 (M0.22) and -5 to 43 (M2.5, high-alpha mechanism; also -5 to 20 with straight sting).
- Stated precision (95 % bands, Taylor-series propagation, Sec. 4): M0.22 Re 1.05e5: M +-0.91 %, q +-1.77 %, pd/2V +-1.02 %; Clp +-4.2 % (near min), Cl0 +-0.032 abs, CAT total +-0.10 (min load); CN +-0.64, Cm +-0.70 (min loads, absolute), +-14 %/9 % at max loads. M2.49 Re 1.86e5: M +-0.80 %, q +-1.53 %; Clp +-2.0 %; Cl0 +-0.008; CAT +-0.016; CN +-0.09, Cm +-0.12 (min load abs). Sting pitch attitude +-0.1 deg; moment transfer +-0.005 in; Ix +-0.5 %.
- Report states agreement with Regan (NAVORD 6652, 1964, roll damping) and Shantz & Groves (NAVORD 4516, 1960, static) and no Re effect on Clp (1.86e5 vs 5.97e5) or from the strut/spin-jet tubes at M2.5.

## Reference quantities / sign conventions
- Clp = dCl/d(pd/2V), per radian, dimensionless (Nomenclature "radian^-1"), negative = damping. Cl = roll moment/(q A d), A = pi d^2/4 = 2.545 in^2, d = 1.8 in. Cl0 = static rolling-moment coefficient at p=0 from fin cant, averaged over roll angle (positive in the spin-up sense). CN = normal force/(qA); Cm = pitching moment/(qAd) about Xp = 6.1 cal (nose-up positive; stable slope negative); Xcp = 6.1 - Cm/CN calibers aft of nose.
- CAT = total axial force coefficient including base drag; no base pressures were recorded, no base correction applied; axial force negative at high alpha / low Mach is suspected to be due to high base pressure (report). Rows here are alpha=0 only.

## Caveats
- All coefficients at p ~ 100 rad/s (33 rad/s at M0.22, Fig 19a text) spin; Magnus forces assumed negligible at that spin, not at p=0.
- M0.22 CN markers sit under the M2.49 markers up to alpha~35 deg, so no M0.22 CN/CNa/Xcp rows were produced (only Cm). Fig 18a CNa at M2.49 (9.6/rad, with A = pi d^2/4) is a secant slope from -5..5 deg; CN is nonlinear above ~5 deg.
- Fin-cant models (delta 2.5/5) were used for the spin-up Clp, Cl0 and static data; delta=0 spin-down Clp coincides at M2.5.
- Model is on bearings with open/blunt base; free spin means tunnel-wall interference and blockage corrections are not mentioned in the report (assumed none). Tunnel A subsonic operation (M0.22) is a choked-throat configuration with Re_d only 1e5, i.e. low-Re laminar-flow regime; interpret with care.
- Moment reference differs from the ANF literature convention (this report: Xp = 6.1 cal).
