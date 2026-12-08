# NASA TN D-3182 (Yuska 1966): thick swept wedge fins on a sounding-rocket second stage, Mach 1.79-3.47

**Split:** holdout

## Registry notes

* Wind-tunnel data (Lewis 10x10 ft and 8x6 ft supersonic tunnels), sting-mounted, strain-gage balance. Variants `model_a`, `model_b`, `model_c` (rows carry `vehicle=model_x`). `CNa` and `Xcp_cal`: the report's slope of the least-squares line through CN and CM over alpha -3 to 4 degrees, `Xcp/d = l/d - dCM/dCN`, digitised from Fig. 4; the model is evaluated at `alpha_deg = 0`. `reynolds` converted from per foot to per metre.
* Rows of the roll-45 ("cross") orientation are `use=reference`: the model's fin lift for 3 or more evenly spaced fins does not depend on roll.
* `CA_nobase` (Fig. 5, base pressure adjusted to freestream, i.e. without the base) is `use=reference` for all three models: the fins are a 10 degree single wedge with a 1.6 in blunt trailing edge, which no `FinCrossSection` can represent; it becomes scoreable when the model has one.
* **Uncertainty:** digitising only (0.015 to 0.15 in `CNa`, 0.015 to 0.03 cal in `Xcp_cal`); the report states none and says the experimental scatter is larger (the 10x10 ft and 8x6 ft `CNa` differ by 0.2-0.5 near Mach 2). The registry floors (3 % of `CNa`, 0.1 cal of `Xcp_cal`) apply.
* Geometry gaps: see the comments of `geometry.toml` (nose is a 3/4-power ogive mapped to the K = 1/2 parabola; fin thickness; fin position scaled from the drawing; 0.8 degree fin cant ignored; sting about 5 in in diameter not modelled).


## Split assignment

Report NTRS 19660004864; category B, 1st of 4: holdout. Assigned by the rule of `docs/validation.md` from the category and the report number alone, before the model was run on this configuration.

---

## Original source notes of the digitiser (verbatim)

# Source: NASA TN D-3182 (Yuska, 1966)

## Citation
Yuska, Joseph A.: *Static Aerodynamic Characteristics of a Rocket Vehicle with Thick Wedge Fins and Sweptback Leading and Trailing Edges.* NASA Technical Note TN D-3182, Lewis Research Center, Cleveland, Ohio; National Aeronautics and Space Administration, Washington, D.C., January 1966 (report date; text signed October 4, 1965). NASA-Langley 1966 E-2774. 14 numbered pages + covers.
URL: https://ntrs.nasa.gov/citations/19660004864 (local PDF: /tmp/aero-data/_pdf/19660004864.pdf)

## What was measured
Three 1/5-scale models (A, B, C) of the second stage of a two-stage sounding rocket: 3/4-power nose, 6 in diameter cylinder, four trapezoidal swept, thick (10 deg included angle) wedge fins. Sting-mounted in the Lewis 10x10 ft supersonic tunnel (M 2.00-3.47) and 8x6 ft supersonic tunnel (M 1.79-2.08). Three-component bearing-type strain-gage balance inside the model (normal forward, normal rear, axial). Angle of attack from a pendulum-type strain-gage transducer in the nose. Alpha -3 to 10 deg. Measured wind tunnel data (NOT free flight). Calculated curves in the report (method of NACA TR 1307 with wedge factor) are theory and are NOT included in data.csv.

Test conditions (Table II, PDF p. 8): 10x10 ft: M 2.00/2.09/2.38/2.78/3.17/3.47, total pressure 1430/1492/1725/2545/3570/4695 lb/ft^2 abs, dynamic pressure 511/507/482/522/529/544 lb/ft^2, Re/ft = 2.49/2.48/2.47/2.34/2.41/2.47 x10^6. 8x6 ft: M 1.79/1.88/1.98/2.08, p0 = 3140/3330/3548/3739, q = 1240/1268/1284/1353, Re/ft = 5.03/5.0/4.9/5.03 x10^6. Reynolds in data.csv is Re per ft from Table II (model length 5.49 ft: Re_L about 13.6e6 for 10x10, 27.6e6 for 8x6). Report states no tunnel wall corrections, no measurement-accuracy figures, no transition fixing, no sting-interference correction.

## Data used and how digitised
Report PDF page / printed page numbers:
- Table I (model parameters), Table II (tunnel conditions): PDF p. 8 / printed p. 6 - printed values, used as printed.
- Fig. 1 (geometry, nose ordinates): PDF p. 9 / p. 7 - printed dimensions; a few read from drawing (see geometry.md).
- Fig. 3 (CN and Cm vs alpha): PDF pp. 11-13 / pp. 9-11. Only Fig. 3(a) (Model A, 0 deg roll, 10x10 ft) pages used, Mach 2.00, 2.09, 2.38 only.
- Fig. 4 (CNa and Xcp/d vs Mach, six panels a-c x top/bottom): PDF p. 14 / p. 12. 48 points.
- Fig. 5 (CA vs Mach, three panels): PDF p. 15 / p. 13. 25 points.
- Fig. 6 (calculated only) not used. No numerical tables of the results exist in the report: every number from Fig. 3-5 is read from plots (quality B).

Method: PDF rasterised at 6x (about 430 dpi) with pypdfium2; per panel the horizontal and vertical gridlines were located automatically in the binary image and used as axis calibration (Fig. 4: top y gridlines every 1.0 in CNa, bottom every 0.2 in Xcp/d; x gridlines every 0.5 Mach; Fig. 5: every 0.05 CA; Fig. 3: CN every 0.2, Cm every 0.5, alpha 2 deg per gridline). Symbol centres (circle / square / diamond) were located by template (ring) matching starting at hand estimates, then checked by overlaying the fitted centres on the page (green markers) and viewing them. Mach numbers of points are taken from Table II (nominal), not from pixel x, and the x-pixels agree with these within +-0.03 Mach.
Points: Fig. 4 CNa 25, Xcp 23, Fig. 5 CA 25, Fig. 3 CN 22 and Cm 20 (Model A 0 deg roll, 3 Mach numbers); total 115 rows.

Digitising error estimate (1 sigma): +-2 px at 6x scale = about +-0.2 % of axis span: CNa +-0.05 (up to 0.15 where symbols overlap), Xcp +-0.008 cal (up to 0.03 for the dense cluster at M 1.98-2.09 of Model A), CA +-0.003 (+-0.006 where overlapped), CN +-0.012 (0.02 overlapped), Cm +-0.03 (0.05), alpha in Fig. 3 +-0.15 deg. The uncertainty column is digitising only; the experimental scatter is larger than this and is not quantified by the report (e.g. at M about 2.0 the 10x10 and 8x6 ft CNa differ by 0.2-0.5, and 0 vs 45 deg roll by up to 0.3).
Self-consistency check: least-squares slopes of the digitised Fig. 3(a) CN and Cm points (alpha -3 to 4.5 deg) give CNa = 11.36/11.30/10.76 per rad and Xcp = l/d - dCm/dCN = 8.786/8.681/8.650 cal at M 2.00/2.09/2.38, versus Fig. 4 digitised 11.27/11.45/10.52 and 8.777/8.672/8.543 (all within digitising error, except M2.38 where the Fig. 3 slope uses only 3 points).

## Definitions and conventions in the report
- CN = normal force/(qS), CM = pitching moment/(qSd) about the model base (not the nose, not the CG); S = 0.1964 ft^2, d = 0.5 ft.
- CNa and Xcp: slope of least-squares line through the CN and CM vs alpha data between alpha = -3 and +4 deg (report text); Xcp/d = (l/d) - (dCM/da)/(dCN/da) (eq. 2) measured in calibers from station 0 (nose tip), at zero normal force. CNa "per radian".
- CA = axial force/(qS) at zero measured angle of attack. Balance axial force minus the actually measured base drag, then adjusted to free-stream static pressure at the base: "power-on" equivalent, assuming a jet issuing from the entire base. Therefore CA contains no base-pressure drag (relative to free stream). It includes body+nose wave and friction drag and the fin drag (the report does not say whether the 1.6 in thick blunt fin trailing-edge base is corrected). It is not strictly CD0 (alpha measured is not exactly zero normal-force alpha). No CD0 rows are given for this reason.
- Sign: positive Cm = nose-up for positive alpha; CM about base is positive (center of pressure forward of the base).

## Caveats
- Fig. 4 top panels (b) and (c) have no y-axis labels; the gridlines are identical in layout to panel (a), so the same CNa scale (one gridline per unit) was assumed. Model B/C CNa are consistent with panel (a) at M 2.0 (11.5 vs 11.3), supporting that. Fig. 4 bottom panels carry their own printed Xcp labels (8.4-7.2 for Model B, 8.8-7.6 for Model C, 9.2-8.0 for Model A).
- Fig. 3 plots are drawn with each Mach number's alpha axis offset by 2 deg per curve (six curves per panel); alpha read from the labelled offset axes below the plot (checked against gridlines).
- CN and CM are not zero at zero measured alpha (flow angularity / alpha measurement error in the 10x10 ft tunnel; flow angularity or fin cant error 0.8 deg in the 8x6 ft tunnel), per the report. CN/Cm rows are as plotted (not corrected). Fig. 3 CN/Cm for the nearly overlapping points at M2.38 near alpha = 0 (two diamonds) and for the triangle symbols (M 2.78, 3.17, 3.47) were not digitised.
- Fig. 4: 45 deg roll Xcp at M2.00 (Model A) and 0 deg roll circle at M3.17 (Model A) are hidden under other symbols and are omitted. The 45 deg-roll CNa at M2.00 is partly hidden (sigma 0.15). In Fig. 4(a) CNa/Xcp points near M = 2 form a dense cluster; the identity of each symbol is by x-position vs Table II.
- Sting mounting: the sting of about 5 in diameter (scaled) is only 1 in smaller than the body; sting interference on base pressure was handled only via base pressure taps; wall interference, Reynolds-number and boundary layer transition were not discussed.
- Scale model: 1/5 scale, Re/ft only 2.3-2.5 million per ft in the 10x10 ft tunnel (full scale would be higher).
- Only the 8x6 ft data (M 1.79-2.08) overlap in Mach with the 10x10 ft data at M about 2.0; they differ by the order of the scatter.
