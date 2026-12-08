# Basic Finner (BF), DREV-TM-9703 free-flight models

All dimensions are in calibres (1 cal = d = 30.0 mm nominal) unless noted. Source: Fig. 2 (PDF p.53), Tables I-III (PDF pp.36-38), Sect. 3.1 text (PDF pp.16-17).

## READ FROM THE REPORT
| Item | Value | Where |
|---|---|---|
| Reference diameter d | 30.00 mm nominal (as-measured 29.746-29.979 mm, Table II) | Table I, II |
| Total length | 10.0 cal = 300.0 mm (measured 299.36-300.13 mm) | Fig. 2, Table I/II |
| Nose | sharp cone, half-angle 10 deg (text calls it a "20 deg nose cone" = included angle), length 2.84 cal (2.836 = 0.5/tan10 deg), meplat/tip radius 0.004 cal. Ordinate: r(x) = x tan10 deg for 0 <= x <= 2.84 cal (x from tip, r in cal) | Fig. 2, Sect. 3.1 |
| Body | cylinder d = 1.0 cal from x = 2.84 to x = 10.0 cal; no boattail, no flare, flat base | Fig. 2 |
| Fins | 4 identical rectangular fins, root chord 1.0 cal, exposed span 1.0 cal (measured from body surface; tip-to-tip 3.0 cal), trailing edge flush with the base (fin spans x = 9.0 to 10.0 cal) | Fig. 2 |
| Fin section | "conical in shape" (wedge-like, sharp leading edge) with 0.08 cal thickness at the base (trailing edge); leading-edge radius 0.004 cal; this is a single-wedge/flat-top section with 0.08 cal blunt trailing edge as drawn (Fig. 2 notation "0.08") | Sect. 3.1, Fig. 2 |
| Fin cant | nominal 0, 2 and 4 deg, all four fins same sense (clockwise roll viewed from the rear); pivot about mid-chord (0.50 cal from the fin leading edge in the Fig. 2 detail); measured averages within 0.001 deg of nominal (Table III) | Fig. 2, Table III |
| Mass / inertia (nominal) | m = 1.58 kg, Ix = 1.92e-4 kg m^2 (1.92 kg cm^2), Iy = 9.785e-3 kg m^2 (97.85 kg cm^2) | Table I (units as printed: kg-cm^2) |
| Centre of gravity | 16.50 cm = 5.50 cal from the nose (per-model 5.485-5.541 cal, Table II) | Table I, II |
| Moment reference point | 5.50 cal from the nose (55 % of length) for the pitch and Magnus moments | Sect. 5.2 text (PDF p.22) |
| Reference area | A = cross-sectional area of the projectile (nominally pi d^2/4 = 7.07e-4 m^2); report nomenclature lists A as cross-sectional area | nomenclature |
| Reference length | d (30 mm); roll/pitch rates are non-dimensionalised with d (conventions below) | inferred, see source.md |
| Materials | nose: high-density alloy; body and fins: steel (low-speed models stress-proofed steel; high-speed models AISI 4340 HT, Rc 40-42) | Sect. 3.1 |
| Roll pins | small pin(s) on the model for roll-angle reading; smaller pin clipped off | Sect. 3.1, Fig. 3b |
| Surface/flow | Re (length basis, L = 0.3 m) 6.99e6 to 2.99e7 over Mach 1.06-4.47 (Table V); no boundary-layer trip described | Table V |

## ASSUMED / NOT STATED IN THE REPORT
- Fin planform orientation about the body ("+" vs "x" at the start of flight): not stated; the models roll freely and the multiple fits include several roll orientations.
- Fin leading-edge sweep: 0 (rectangular) - read from Fig. 2; fin cross-section is not drawn in detail (taken as wedge to a 0.08 cal blunt base; the text wording "conical in shape" is ambiguous).
- Fin-body junction fillets: none shown.
- Nose-cone to cylinder junction is sharp; 0.004 cal radii taken as stated.
- CG shift between shots (5.485-5.541 cal) is ignored; the report quotes all moments about 5.50 cal.
- Cma, Cmq, Cnpa are *not* transferred per shot to the individual CG; Xcp is derived by me as 5.50 - Cma/CNa.
