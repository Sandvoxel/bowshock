# Jenke 1976 (AEDC-TR-76-58): Modified Basic Finner, free-spin roll damping and static stability, Mach 0.6 to 2.5

**Split:** training

## Registry notes

* **Report:** L. M. Jenke, AEDC-TR-76-58 (ARO-VKF-TR-76-13), DTIC ADA027027, July 1976: the report's second model, an ogive-nosed finner with four small swept trapezoidal fins at zero cant (`jenke1976-basic-finner` is the other). Wind tunnel (PWT 4T for M0.6-1.3, VKF Tunnel A for M1.5-2.5), high-alpha roll-damping mechanism with the free-spin model on bearings. All values are read from plots (no tables).
* **Finned**, Mach range of the scored rows 0.6 to 2.5. Quantities: `Clp` (alpha = 0: 11 rows, 9 Mach numbers, two Re series at M1.5 and M2.0), `CNa` (9 rows), `Xcp_cal` (18 rows: alpha = 5 and 10 at each Mach number), `CD0` (1 reference row). 38 scored rows, 1 reference row.
* **`Clp`**: free-spin damping `dCl/d(pd/2V)` per rad, alpha = 0 rows of Fig. 12 (zero cant, spin-down after jet spin-up, so there is no cant issue). The curve has a sharp local minimum of |Clp| at alpha = 0 (0.5 to 1.2 below its value at +-2.5 deg, a real feature of the model on this mechanism, not an artefact of the digitiser, I checked the figure); the digitiser read the marker centres under the bold alpha = 0 gridline (+-0.25). At M1.5 and M2.0 the 2.6e5 and 4.1e5 series differ (0.4 to 0.45): both are rows (`Re` per row). alpha = 5 and 10 rows stay in raw.csv (the build-up has no alpha dependence of the damping).
* **`CNa`**: the digitiser's secant of CN over -5..+5 deg (-3.5..+5 at M1.15) in per radian on `pi d^2/4`, evaluated at `alpha_deg = 5`; Xp = 5.0 cal. Uncertainty +-0.8 per rad.
* **`Xcp_cal`**: `5.0 - Cm/CN` calibers at alpha = 5 and 10 deg from the raw CN and Cm rows (Cm about Xp = 5.0 cal, nose-up positive), two rows per Mach number, evaluated at their own alpha (the digitiser's mean row of the two is not used); `u_stated` propagates the digitised CN +-0.1 and Cm +-0.15, the 0.1 cal floor applies when smaller. The alpha = 5 values have the larger error (the Cm/CN of small numbers).
* **`CD0`** (CAT, total axial force including the base, no base pressure measured): the only axial-force value the digitiser could tie to a Mach number is the flat 0.19 curve of Fig. 23b, alpha -5..28 deg, attributed to M0.9 from its alpha range (the range column of the test summary); the nine Mach numbers overlap in a 0.33-0.52 band otherwise. I checked the figure: the identification is plausible (the curve ends at alpha = 28 where the M0.9, 4.17e5 run ends) but the same Mach number at Re_d = 2.6e5 (Fig. 23a) reads about 0.36, so `use=reference`.
* **`reynolds`**: from the nominal test conditions of the report (Section 3.1: Re_d 4.17e5 at M0.6-1.3, 4.13e5 at M1.5 and 1.76, 4.10e5 at M2.0-2.5, 2.58e5 and 2.57e5 for the low-Re series at M1.5 and M2.0) divided by `d = 0.04572 m`; the digitiser's column held the printed text, not a number.
* **Uncertainty:** report's own 95 % bands (Clp +-2.0 to 2.4 %, CN +-0.04..0.17, Cm +-0.07..0.29 at min load) are in `source.md`; the digitiser's column (reading error) is `u_stated`; the written value is the larger of it and the floors (5 % of Clp, 3 % of CNa, 0.1 cal of Xcp, 0.005 of CD0).
* **Geometry gaps:** bearing adapter, strut/sting behind the base, spin-jet tubes (no effect per the report), the 0.002 d edge radius; the fin section (4 deg wedge at both edges, flat middle) is `hexagonal` with the fraction 0.33 of the mean chord, derived in `geometry.toml`.
* **Checked against the PDF page images** (2.2x): Clp(alpha=0) of Fig. 12a-c (-3.5, -2.8, -3.5) and Fig. 12g-i (-3.65/-3.2, -3.1, -2.9; the digitiser's -3.17 at M2.25 and -2.9 at M2.5 agree), CN and Cm of Fig. 21a at alpha 5 and 10, and the Fig. 23 attribution above.


## Split assignment

Report DTIC ADA027027; the same report as the Basic Finner of Jenke 1976, which is training (one report goes to one side). Assigned by the rule of `docs/validation.md` from the category and the report number alone, before the model was run on this configuration.

---

## Original source notes of the digitiser (verbatim)

# Source
**L. M. Jenke**, "Experimental Roll-Damping, Magnus, and Static-Stability Characteristics of Two Slender Missile Configurations at High Angles of Attack (0 to 90 deg) and Mach Numbers 0.2 Through 2.5", AEDC-TR-76-58 (ARO-VKF-TR-76-13), Arnold Engineering Development Center, Air Force Systems Command (von Karman Gas Dynamics Facility; PWT Tunnel 4T for M 0.6-1.3), July 1976, for AFFDL (monitor R. C. Nelson). DTIC ADA027027 / NTIS AD-A027 027.
URL: https://apps.dtic.mil/sti/tr/pdf/ADA027027.pdf (archive: https://archive.org/details/DTIC_ADA027027). Local PDF /tmp/aero-data/_pdf/DTIC_ADA027027.pdf. PDF page = printed page + 4.

## Data used (Modified Basic Finner, M 0.6-2.5, zero cant)
All data are PLOTS (no tables). Digitised from PDF page renders (pypdfium2, scale 5), gridlines detected automatically and used for linear calibration (checked by overlaying), markers read at alpha = 0, 5, 10 deg (and CN/Cm secant from -5).

| Data | Figure | PDF pages (printed) | Rows |
|---|---|---|---|
| Clp vs alpha, M0.6, 0.9, 1.15 | Fig 12a-c | 60 (56) | Clp at alpha 0, 5, 10 |
| Clp, M1.3, 1.5, 1.76 | Fig 12d-f | 61 (57) | same |
| Clp, M2.0, 2.25, 2.5 | Fig 12g-i | 62 (58) | same (M2.0 alpha=0 only) |
| CN, Cm vs alpha (Re_d 2.6e5/4.1e5 overlaid) | Fig 21a-i | 96-104 (92-100) | CN, Cm at alpha 5, 10 per Mach; CNa and Xcp derived |
| CAT vs alpha | Fig 23a,b | 113 (109) | 1 (M0.9 only; see caveat) |
Geometry: Fig 2 (PDF 25), Nomenclature (PDF 114-116).
Not transcribed: Cl0 (no cant tested), Magnus Cy_p/Cn_p (Figs 16, 17), Cy/Cn (Fig 22), total-roll-moment CQT vs spin (Fig 10), autorotation (Fig 11), nonlinear-damping map (Fig 13), alpha > 10 deg, CA for other Mach numbers (see caveat).

## Number of rows: 82 (Clp 27, CN 18, Cm 18, CNa 9, Xcp 9, CA 1; see CSV)

## Digitising error
Marker centres +-0.1 gridline spacing. Clp +-0.2 (alpha 5, 10) and +-0.25-0.3 at alpha 0 (marker centre hidden under the bold alpha=0 gridline and a sharp dip); CN +-0.1; Cm +-0.15; CNa +-0.8/rad; Xcp +-0.3 cal. The Fig 21 curves are thick merged blobs; values at alpha=-5 were read for CN only (Cm at -5 shows two Re series that differ).

## Test facility, conditions, accuracy
- Free-spin roll-damping technique with zero cant (spin-down after jet spin-up) on the high-alpha mechanism; WIND TUNNEL. M0.6-1.3: PWT Tunnel 4T (48 x 48 in, perforated variable-porosity walls 0.5-10 %, p0 7.85-12.64 psia); M1.5-2.5: VKF Tunnel A (40 x 40 in). Nominal conditions (Sec. 3.1): M0.60 p0 7.85/12.64 psia, V 678 ft/s, Re 1.73e6/2.79e6 per ft, Re_d 2.60e5/4.17e5; M0.9 Re_d 2.60e5/4.17e5; M1.15 and 1.30 Re_d 4.17e5; M1.5 2.58e5/4.13e5; M1.76 4.13e5; M2.0 2.57e5/4.10e5; M2.25 4.10e5; M2.49 2.57e5; M2.50 4.10e5. Table of alpha ranges in report Sec. 3.1.
- Precision (95 %, Sec. 4): M 0.2-1.3 %, Re_d to +-0.34 %, pd/2V +-0.5-1.0 %; Clp +-2.0-2.4 % (+-3.2 % max); CN +-0.04-0.17 (abs, min load), Cm +-0.07-0.29; CAT +-0.008-0.05 (min load) / +-1.4-23 % (max load). Pitch attitude +-0.1 deg. Wall interference: perforated-wall 4T with porosity control; no explicit corrections stated.
- Report: no Re effect on stability; only small effect on axial force; Re effect on Clp small, largest at alpha<30 deg at M1.5 and 2.0.

## Reference quantities / sign conventions
- Clp = dCl/d(pd/2V) per radian, dimensionless, negative = damping, Cl = roll moment/(q A d), A = 2.545 in^2, d = 1.8 in; only the linear (or slightly nonlinear, marked by solid symbols) damping values are published. CN = normal force/(qA); Cm = pitching moment/(qAd) about Xp = 5.0 cal (nose-up positive); Xcp = 5 - Cm/CN calibers from nose tip (positive aft) using alpha=5 and 10 deg ratios.
- CAT = total axial force incl. base drag, p ~ 100 rad/s, no base pressures measured, no base correction.

## Caveats
- Clp has a sharp local minimum |Clp| at alpha=0 (Fig 12). Re 2.6e5 and 4.1e5 data overlay at the small alpha used; at M1.5 and M2.0 the two Re series differ and both are given.
- CA: in Fig 23 the nine Mach numbers overlap in a band at CAT 0.33-0.52 (Re_d 4.1e5) and 0.34-0.45 (2.6e5) at alpha=0; only the flat 0.19 curve (alpha -5 to 28) could be tied to a Mach number (M0.9, 4.17e5, from the test summary's alpha range) - this identification is an inference; M0.6 low-alpha axial force could not be separated.
- Cm at alpha = -5 deg is not reported (two Re series differ by ~1). Cm(alpha=0) is ~0 (+-0.1).
- Xcp from fixed-alpha ratio, not Cma/CNa; the secants of Cm/CN near zero are poorly resolved, so use Xcp(5-10 deg).
- Report: subsonic data at alpha>~30 deg are very nonlinear and autorotation occurs (M<=0.9, alpha>45 deg); not relevant to the small-alpha rows.
