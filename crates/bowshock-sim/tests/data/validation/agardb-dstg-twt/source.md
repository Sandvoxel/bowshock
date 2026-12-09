# AGARD-B standard models, D = 75 mm and 100 mm, in the DST Group Transonic Wind Tunnel (Melbourne), Mach 0.5 to 1.2

**Split:** training

## Registry notes

* Source: J. Dawes-Lynch and S.-K. Lee, "Testing of AGARD-B Standard Models in the DST Group Transonic Wind Tunnel", AFMC 2018, paper 618 (4 pages; the PDF is not in /tmp/aero-data/_pdf, so rows were not re-checked against the page images; the digitiser reports overlay checks and agreement of the 75 mm CNa/Xcp with VTI/NAE data). No NTRS/DTIC id. Wind-tunnel data only, with a tail sting. Fins: yes (the delta wing, as a lifting pair). Same model series as `agardb-t38-transonic` (other tunnels/papers; no overlap of data).
* Two variants: `vehicle=d75` (2017 series; Figs 3-5 polars, from which the digitiser derived CNa, Xcp and the zero-lift forebody drag at M = 0.6, 0.8, 1.0) and `vehicle=d100` (2018 series; Fig. 6 zero-lift drag at 12 Mach numbers 0.50-1.19). Geometry is identical in units of D. Scored rows: d75: 3 `CNa` + 3 `Xcp_cal` + 3 `CA_nobase` (M 0.6-1.0); d100: 12 `CA_nobase` (M 0.50-1.19). 21 scored rows, 12 `use=reference` (the d100 `CD0`, below); Mach 0.5 to 1.19.
* `CD0` = the paper's TOTAL drag with base (Fig. 6), `CA_nobase` = the forebody drag CDf (base drag removed; Fig. 6 for d100, quartic fit at CL = 0 for d75). The paper computes the base drag from two base-pressure taps assuming constant pressure over "the model base area" (full base vs annulus around the sting not stated). The Fig. 6 CDb rows (CD - CDf) and all alpha-sweep CN/CD/Cm points stay in `raw.csv` only. The digitiser checked CDf + CDb = CD at the 12 Mach numbers (e.g. M 0.5: 0.02536 vs 0.02529 on wing area).
* **The 12 `CD0` rows are `use=reference` (2026-12-09): the base was disturbed by the rear sting.** The paper's own base drag (`raw.csv`, `CDb`, body area) is 0.123-0.130 at Mach 0.5-0.6 and then falls to 0.061 at Mach 0.90, 0.033 at 1.00 and 0.027 at 1.05, where a base with nothing behind it rises: Hart's free-flight body (NACA RM L52E06, Fig. 8) has 0.155 to Mach 0.9 and 0.216-0.239 at Mach 1.0-1.05. A rear sting raises the subsonic and transonic base pressure (Hart flew the same body with a 0.6-diameter sting: 40-44 % less base suction at Mach 0.8-1.0; Lee & Summers, NACA RM A57I09: 16-25 % with a long 0.25-diameter sting, 65 % at Mach 1.0 with a short one), so the total is not the with-base drag of the free model (`docs/research/base-drag.md` section 2). The `CA_nobase` rows do not contain the base and stay scored.
* Reference quantities: the paper does not state S_ref or the moment length. The digitiser assumed the standard AGARD-B reference (wing area 6.928 D^2, MAC 2.309 D, moment point 5.943 D from the nose) because the data reproduce the VTI/NAE/AEDC curves plotted in the paper [INFERENCE], and converted all forces to the body area pi D^2/4 (x 8.8213). The conversion applies to Fig. 6 as well (CD0 of d100 at M 0.5 total 0.222 body-area = 0.0252 wing-area).
* `reynolds`: blank. The paper gives only the tunnel envelope (1.8-29e6 per m) and no per-run value, so the model uses sea-level standard air for both sizes (the 75 and 100 mm models differ by 4/3 in Re at equal tunnel conditions, undocumented). Mach numbers of Fig. 6 are as digitised (nominal 0.5 ... 1.2; deviations up to 0.004).
* Uncertainty: d100 rows: half of the plotted instrumentation bias-limit half-bar (assuming 95 % = 2 sigma, AIAA S-071A [INFERENCE]), 0.0024-0.011 body-area; d75 CNa: fit se + 3 % (about 0.7 per rad); Xcp stated 0.03 D; d75 CA_nobase none stated. The registry floors (3 % of CNa, 0.1 cal of Xcp_cal, 0.005 of CA/CD0) apply where larger (every d75 Xcp and CA_nobase, and some d100 rows). CNa is at alpha = 0 (initial slope of a cubic fit over |alpha| <= 8 deg).
* Judgement/suspicious: the 75 mm forebody drag (about 0.107 body-area at M 0.6-0.8) is 10-20 % above the 100 mm Fig. 6 values (about 0.096-0.097), and at M = 1.0 the 100 mm value (0.153) is the outlier against VTI T-38 and the 75 mm result (digitiser's note); possible wall interference on the larger model (blockage 1.21 %, no correction stated). Both are scored as separate measurements; no averaging. The authors also report model-size differences in Cm for M >= 0.9 (not scored).
* Geometry gaps: tail sting (diameter and length not printed) and the base annulus; the nose contour mapped to the tangent ogive; wing t/c 4 % assumed (not printed) and taken on the exposed root chord; wing inside the body not modelled; wall interference not corrected (slotted walls, about 5 % open).


## Split assignment

Report dawes-lynch2018 (AFMC 2018 paper 618); category A, 10th: training. Assigned by the rule of `docs/validation.md` from the category and the report number alone, before the model was run on this configuration.

---

## Original source notes of the digitiser (verbatim)

# Source: AGARD-B standard model tests in the DST Group Transonic Wind Tunnel, M = 0.5 ... 1.2

MEASURED wind-tunnel data only (the red-square CFD curve in the paper's Fig. 8 and the AEDC/NAE/VTI/CSIR comparison curves re-plotted there were NOT extracted).

## Citation
- J. Dawes-Lynch (QinetiQ, Melbourne) and S.-K. Lee (Defence Science and Technology Group, Melbourne), "Testing of AGARD-B Standard Models in the DST Group Transonic Wind Tunnel", Proceedings of the 21st Australasian Fluid Mechanics Conference, Adelaide, Australia, 10-13 December 2018 (4 pages; paper 618).
- URL: https://people.eng.unimelb.edu.au/imarusic/proceedings/21/Contribution_618_final.pdf (open access, AFMC proceedings archive). The underlying report is cited as Dawes-Lynch & Snowden, DST-Group-CR-2018-0052 (not retrieved).

## Facility, models, test conditions (as stated in the paper)
- DST Group Transonic Wind Tunnel: closed-circuit continuous tunnel, M = 0.3-1.2 (fixed M=1.4 nozzle option), stagnation pressure 30-200 kPa, Re 1.8-29e6 per metre (envelope; the Re of the individual runs is NOT stated, so the reynolds column is empty), test section 0.8 x 0.8 m x 2.7 m with tapered longitudinally slotted walls (open-area ratio about 5 %) and a throttled plenum-evacuation system; stagnation temperature +-2 C, humidity ~1200 ppm.
- Models: AGARD-B D = 75 mm (Figs 3-5, 8; labelled "DST 2017 (D = 75 mm)") and D = 100 mm (Fig. 6; second series, 2018); frontal blockage 0.91 % / 1.21 % at alpha = 0 (3.89 % / 5.18 % at 15 deg). Six-component strain-gauge balance (Table 1 standard errors: drag 1.61 N of +-350 N, normal 2.18 N of +-2500 N, pitching 0.13 Nm of +-200 Nm); 16-bit A/D, 7 Hz low-pass, 25 samples at 10 Hz per point; sting/balance deflection measured and used to correct attitude. Base pressure at two taps 180 deg apart (ESP +-5 psid); the paper computes base drag assuming the base pressure is constant over "the model base area" (full base vs annulus not stated).
- Corrections / uncertainty: bias and precision uncertainties propagated by automatic differentiation (AIAA S-071A). No wall-interference correction mentioned [INFERENCE: none applied]; the authors attribute differences in dCL/dalpha vs AEDC/CSIR, and larger Cm differences of the 100 mm model at M >= 0.9, to possible wall interference. M=0.8 CL shows a nonlinearity (vortex-burst related) at 12-14 deg; Fig. 7 (CL vs alpha at M=0.7-0.9, alpha 10-15 deg, step change and hysteresis at M=0.9) was NOT digitised.
- Measurement statement used for uncertainties: Fig. 6 plots instrumentation bias-limit error bars (extracted exactly). The unc column holds half of the plotted half-bar, assuming the bias limits are 95 % (2 sigma) values as in AIAA S-071A [INFERENCE]. Alpha-sweep rows (D=75 mm) carry no uncertainty (not quantified in coefficient units in the paper).

## What was extracted (all VECTOR graphics, read directly from the PDF content stream)
| Paper item | PDF page | Content | Points | Rows |
|---|---|---|---|---|
| Fig. 3 | 2 | CL vs alpha, M = 0.6, 0.8, 1.0 (red "DST 2017" markers; offsets -0.3 / 0 / +0.3 removed) | 3 x 19 | CN rows |
| Fig. 4 | 2 | CDf vs alpha (offsets -0.1 / 0 / +0.1 removed) | 3 x 19 | CD rows |
| Fig. 5 | 3 | Cm vs alpha (offsets -0.1 / 0 / +0.1 removed) | 3 x 19 | Cm rows |
| Fig. 8 | 4 | Cm vs alpha, D=75 mm (black circles), M = 0.9, 1.1, 1.2 (offsets -0.05 / 0 / +0.05 removed) | 3 x 18 | Cm rows |
| Fig. 6 | 3 | CD (total), CDf (forebody), CDb (base) at alpha = 0 vs Mach, D = 100 mm, 12 Mach numbers 0.50-1.19 with bias-limit bars | 3 x 12 | 36 rows |
Derived by me: CNa, Xcp, CD0 at M = 0.6, 0.8, 1.0 from the D=75 mm polars (9 rows).
Total 270 rows: Cm 111, CN 57, CD 57, CD0 27, CDb 12, CNa 3, Xcp 3.

## How digitised and accuracy
- The figures are vector graphics (Matlab-style colours). I iterated over the page's path objects (pypdfium2), identified marker objects by style (red 13-segment circles = DST 2017; black open circles = D 75 mm in Fig. 8; black/blue/orange circles in Fig. 6 = CD/CDf/CDb), removed legend markers, and calibrated each panel on its grid-line objects (e.g. Fig. 3: alpha -5 and 20 at local x = 80.1 and 391.4; CL -0.6 and 1.2 at y = 36.0 and 287.1; Fig. 6: M 0.2 and 1.2, CD 0 and 0.05). Curve families (three Mach numbers per panel, vertically offset by the authors) were separated by sorting the three markers at each alpha station (curves do not cross), then the stated offsets were subtracted. The three Mach curves have slightly different alpha grids (e.g. first point -6.23 / -6.31 / -6.37 deg), which is kept as digitised (presumably real: Mach-dependent sting deflection).
- Positional accuracy < 0.1 pt, i.e. < 0.002 deg in alpha, < 3e-4 in CL, < 1e-4 in CDf, < 2e-4 in Cm (published units); Fig. 6: < 3e-5 in CD and Mach to +-0.0015. The Mach values in Fig. 6 deviate from nominal by up to 0.004 (0.597, 0.802, 1.148, 1.194...): kept as digitised. The markers' centre bounding boxes were found to sit 0.37 pt (0.00007 in CD) above the error-bar mid-points; the Fig. 6 values use the bar mid-points (data positions).
- Consistency checks: CDf + CDb = CD at all 12 Mach numbers (e.g. M=0.5: 0.01135 + 0.01401 = 0.02536 vs 0.02529); VTI/NAE agreement of the D=75 mm polars: CNa(wing) at M=0.6 2.56 (VTI/T-38 2.66, NAE 2.53), at M=1.0 3.05 (VTI 3.07); Xcp 5.48 D at M=0.6 (VTI 5.49), 5.72 D at M=1.0 (VTI 5.74). Overlay of the converted values on the original figures (matplotlib re-plots against the page images) was used for visual verification.

## Derived values
- CNa: odd cubic fit of CN = CL cos(alpha) + CDf sin(alpha) over |alpha| <= 8 deg (15 points), converted to the body reference area by x8.8213; uncertainty = fit se + 3 %. M=0.6: 22.6, 0.8: 23.5, 1.0: 26.9 per rad (body-area reference).
- Xcp: Cm-vs-CN regression, Xcp = 5.943 D - 2.309 D dCm/dCN (assumes the paper's Cm uses the AGARD-B MAC reference length; moment point 5.943 D printed in Fig. 2). Uncertainty 0.03 D.
- CD0 (forebody): quartic fit of CDf at CL=0. D=75 mm values (0.0121, 0.0121, 0.0210 wing-ref at M=0.6, 0.8, 1.0) are about 10-20 % above the D=100 mm Fig. 6 forebody values at the same Mach (0.0110, 0.0108, 0.0175): at M=1.0 the VTI T-38 result (0.0202) and the D=75 mm DST result agree, the 100 mm Fig. 6 value is the outlier. The paper only says CDf of Fig. 6 agrees with CSIR up to M=0.95 and differs above M=1.0; the larger model may be affected by wall interference [INFERENCE].

## Caveats
- Reference area / moment length not stated (assumed standard, see geometry.md). No Reynolds numbers per test. No uncertainty on the alpha-sweep data. The D=100 mm model Cm differs from the D=75 mm model for M >= 0.9 (Fig. 8: dCm/dalpha is larger for the 100 mm model at M=1.1 and the curves diverge at alpha > 2.5 deg and, at M=1.2, above 12 deg, per the paper), so the Fig. 8 rows at M=0.9-1.2 (D=75 mm) are the better free-air proxy per the authors' RANS comparison at M=1.2.
- Sting dimensions unknown, so sting/base interference on CDb cannot be assessed.
