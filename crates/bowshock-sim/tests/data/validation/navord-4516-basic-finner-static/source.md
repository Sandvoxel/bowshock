# NAVORD Report 4516 (Shantz & Groves 1960): Basic Finner static normal force and centre of pressure, NOL Supersonic Tunnel No. 1, Mach 1.58-3.86

**Split:** training

## Source

* Irving Shantz and Robert T. Groves, "Dynamic and Static Stability Measurements of the Basic Finner at Supersonic Speeds", NAVORD Report 4516 (Aerodynamics Research Report 390), U.S. Naval Ordnance Laboratory, White Oak, Maryland, 14 January 1960 (published September 1960; distribution limitation lifted by USNOL letter of 29 August 1974, "approved for public release"). DTIC AD0245560, <https://archive.org/details/DTIC_AD0245560> (PDF <https://archive.org/download/DTIC_AD0245560/DTIC_AD0245560.pdf>, 55 pages; the OCR text layer contains no usable numbers, everything was read from the rendered page images).
* Aeroballistic Supersonic Tunnel No. 1 (NOL 40 x 40 cm blow-down tunnel, fixed block nozzles), 1.000 in diameter static model on an internal strain-gage balance (NAVORD 2972), Mach 1.58, 1.76, 2.17, 2.48, 2.88, 3.22 and 3.86 (Mach range 1.58 through 3.86, abstract and paragraph 3), Re = 3.79, 3.54, 3.00, 2.65, 2.21, 1.90 million on the 10 in model length at the first six Mach numbers (Appendix B). Measured wind-tunnel data. Roll angles 0 and 45 deg (Figs. 2-15 titles); C.G. (moment centre) 6 calibers from the nose.

## What is registered (`data.csv`)

* `CNa` (6 rows): Fig. 29 "C_N alpha vs Mach number", the **static-test** squares (the figure also carries the free-oscillation circles and the BRL range triangles, not used): normal-force slope per radian (paragraph 16, symbol list: C_N alpha is per radian; S = pi D^2/4). Read from the page image rotated upright: the CN-alpha axis (5 / 10 / 15 / 20 gridlines) gives 27 display px per unit, the squares were located by eye and checked by overlaying markers on the page (agreement within the symbol size); values 13.37, 12.44, 10.11, 9.48, 9.70, 8.37 at Mach 1.58, 1.76, 2.17, 2.48, 2.88, 3.22.
* `Xcp_cal` (6 rows): Fig. 30 "Center of pressure vs Mach number", static-test diamonds: C.P. in calibers from the nose: 8.25, 7.88, 7.42, 7.21, 6.99, 6.91 (same Mach numbers); and 1 row from Fig. 14 (M = 3.86, roll 0): the CP panel (CP axis 6 to 7) is flat between alpha 4 and 16 deg at 6.40 cal; `alpha_deg = 4`. The CP at small alpha is scatter (CN and Cm both near zero; Fig. 2 shows the same at M = 1.58).
* 13 rows, all scored, 0 `use=reference`. All digitised from plots (the report prints no table of the static coefficients).
* **Uncertainty.** The report gives no accuracy figure for the static results. `CNa` 0.20 (reading about 0.1 plus the symbol size); `Xcp_cal` 0.15 (reading 0.05 cal; the report states that the "maximum spread of the data" of its three techniques (free oscillation, static, BRL range, Fig. 30) "are of the order of three percent of total length" = 0.3 cal, 0.15 is about the half-width). The registry floors (3 percent of `CNa`, 0.1 cal) apply at scoring. Which roll angle the Fig. 29/30 static points correspond to is not stated (the Basic Finner has four fins, so the model's value does not depend on roll; the roll-45 curves of Figs. 3, 5, 7, 9, 11, 13, 15 were not read).
* Not registered: the M = 3.86 `CNa` (Fig. 14 CN panel read with a tilted, skewed grid at about 7 percent), the individual Fig. 2-15 curves (CN, Cm, C.P. vs alpha to 22 deg, 14 figures: the normal-force and CP values at small alpha are within the summary rows), and the dynamic data (Figs. 16-28, `Cmq` + `Cm alpha-dot` of the free-oscillation tests at 1.500 in model diameter): the damping coefficients are a sum, not a registry `Cmq`.

## Geometry (see `geometry.toml`)

Fig. 1: 20 degree included-angle cone on a cylinder, overall length 10 D, four cruciform fins flush with the base; "ten caliber basic finner with four rectangular fins" (paragraph 4). The dimension text on the scan is illegible (chord and span label read as D and 3D tip to tip, thickness 0.08), so the fin dimensions are those of the same configuration in the `basic-finner` folder (1 cal chord, 1 cal exposed span, 0.08 cal trailing-edge thickness): judgement call. The fin is a single wedge (sharp leading edge, blunt trailing edge) which no `FinCrossSection` represents (`double_wedge` used as in `basic-finner`).

## Split assignment

Assigned by the rule in docs/validation.md ("The split"), from the report number, the quantity and the Mach range alone, before the model was evaluated on this configuration: step 1, the vehicle is the Basic Finner, a training vehicle: training, outside the alternation.
