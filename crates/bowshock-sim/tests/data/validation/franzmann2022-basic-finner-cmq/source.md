# Franzmann et al. 2022 (Aerospace 9, 51): Basic Finner pitch damping by wire-suspension free oscillation, Mach 0.6 to 2.0

**Split:** training

## Registry notes

* **Report:** C. Franzmann, F. Leopold, C. Mundt, "Low-Interference Wind Tunnel Measurement Technique for Pitch Damping Coefficients at Transonic and Low Supersonic Mach Numbers", Aerospace 9(2), 51 (2022), doi 10.3390/aerospace9020051 (open access; no NTRS/DTIC number). Wind tunnel (ISL trisonic, 263 wind-on runs, 22 test cases of Table 1), model hung on wires, pitch angle history from a high-speed camera. Not CFD: the CFD, free-flight and DREV points of the paper's figures are not in the data.
* **Finned**, Mach range of the scored rows 0.6 to 2.0. Quantity `Cmq` only (`Cmq + Cm_alphadot` per radian of `q d / 2V`, `d = 20 mm`, `A = pi d^2/4`, about the moment point `cg_cal = 6.0` calibers from the nose; for the glued models the centre of rotation is the CG; for the gripped ones (cases 1, 3, 6, 18) the authors converted to the CG with their Eq. 5 using Cma and CNa of a CFD study, which is a model-dependent step: those rows keep their tag). 17 scored rows, 2 reference rows.
* **Rows are the digitiser's symbols of Fig. 11 / Fig. 10**, snapped to the nominal Mach number of Table 1; two glued-steel symbols combine several overlapping cases (the notes name them: M0.6 cases 2 and 4, M0.8 cases 6-9, M0.9 cases 11 and 12) and are one mean row each, since the figure cannot be unmerged; I checked them against the page image (M0.6: 326/334 black, 335 aluminium, 357 and 367 purple gripped, all within the symbol size). The note "cases 6-9 steel glued" is the digitiser's, but case 6 of Table 1 is gripped (a label slip only).
* **`reynolds`**: the paper gives no Reynolds number, but Table 1 lists the total pressure of each test case. Derived per metre as `rho V / mu` from `p_tot` and an ASSUMED total temperature of 290 K (blowdown tunnel, ambient: [INFERENCE], the temperature is not stated; a +-15 K error moves Re by under 6 %), isentropic static state, Sutherland viscosity; for merged rows the mean `p_tot` of the cases. The paper reports that the influence of Re on these derivatives is small.
* **Uncertainty:** the paper's own uncertainty is 2 % to 8 % of the value for most cases (the plotted error bars of M0.6 and M0.9 reach +-10 to +-35); the digitiser's column (about max(5 %, digitising 2) with 10-20 where the plotted bar is wide) is `u_stated`; the written value is the larger of it and the 5 % floor of `Cmq`.
* **`use=reference`**: the two Shantz and Groves (1960, NAVORD 4516) points at M1.888 and 2.147 that the paper replots in Fig. 10, read by eye from a grid: a secondary source whose moment reference the 2022 paper does not restate.
* **Geometry gaps:** the suspension wires (wire drag below 10 % of the damping per the paper), the release-mechanism bore in the afterbody; the fin section is the double wedge as in `basic-finner` (real: sharp leading edge, blunt trailing edge of 0.08 D, per DREV-TM-9703, because the 2022 drawing only gives 0.08 D). The nose tip is taken as sharp (the DREV original has R 0.004 D).
* **Model note:** the Cmq the model computes is a strip theory of the lifting components (`Cmq` row of the template); the wire-suspension value contains the unsteady Cm_alphadot and nonlinear transonic terms the strip theory lacks: a difference there is the point of the dataset, not an error of the data.


## Split assignment

Report Aerospace 9(2):51 (2022); the Basic Finner is a training vehicle (rule 3, same vehicle). Assigned by the rule of `docs/validation.md` from the category and the report number alone, before the model was run on this configuration.

---

## Original source notes of the digitiser (verbatim)

# Source: Basic Finner pitch damping, wind tunnel (wire suspension)

**Citation.** C. Franzmann, F. Leopold, C. Mundt, "Low-Interference Wind Tunnel Measurement Technique for Pitch Damping Coefficients at Transonic and Low Supersonic Mach Numbers", *Aerospace* 9(2), 51 (2022). DOI 10.3390/aerospace9020051. https://www.mdpi.com/2226-4310/9/2/51 (open access, CC BY 4.0; PDF fetched from https://www.mdpi.com/2226-4310/9/2/51/pdf, copy at /tmp/aero-data/_pdf/mdpi51.pdf).
Facility: ISL (French-German Research Institute of Saint-Louis) trisonic wind tunnel, Mach 0.6-2.0 (tunnel total pressure 1.5-3.5 bar per Table 1 of the paper).

**What is measured.** `Cmq + Cm_alphadot` (the pitch-damping sum, per radian, based on D and A = pi D^2/4) of the Basic Finner by a free-oscillation method on wires: pitch angle history from a high-speed camera, damping from the decay. 22 test cases (Table 1; 263 wind-on runs), steel and aluminium models, glued and gripped wire attachment. This is a MEASURED wind-tunnel dataset (not CFD).

**Quantity gap it fills.** The repo's ANF data (`bowshock-gasdynamics::anf`, DREV-TM-9703) cover CNa, Xcp and CD0 only; this adds dynamic derivative Cmq over Mach 0.6-2.0, including the transonic band 0.8-1.3 that the DREV range tests lack.

**How digitised.** Fig. 11 (PDF page 13, Cmq+Cm_alphadot over Mach for the transonic range) and Fig. 10 (page 12, full range). The page was rendered at 6x and the symbols located by colour segmentation (black / purple / teal diamonds = steel glued / steel gripped / aluminium glued) and eroded blob centroids; axis calibration from the printed tick marks (Fig. 11: y -260 at row 350 px, -440 at row 875 px at 2.5x scale, 20 per 58.3 px; Mach 0.4 at column 536 px, 0.2 per 123 px). Points snapped to the nominal Mach number of each test case in Table 1 of the paper (the symbols are offset up to -0.01 in Mach for overlap). 17 points from the paper's own tests + 2 replotted Shantz & Groves points (Fig. 10, read by eye on the grid).
Two glued-steel points at M 0.8 and M 0.9 each combine several overlapping test cases (so the stated value is a mean); two others (M 0.8 aluminium, M 1.28 steel-glued) were partly hidden and read by hand.

**Estimated error.** Digitising error about +-2 on |Cmq| (1 px = 0.34); the measured values' own uncertainty is larger and is what `uncertainty` reports: the paper states 2 % to 8 % for most test cases (Section 6.1), with larger error bars at M 0.6, 0.9 for gripped / glued wire cases (error bars of +-10 to +-35 visible in Fig. 11). The `uncertainty` column therefore uses max(5 % of value, digitising) with 10-20 where the plotted error bar is wide. The repo's DREV free-flight Cmq values have 10-30 % error, per the paper.

**Caveats.**
- Moment reference is the CG (6.0 D from the nose) for the glued models; for the gripped model the rotation centre differs and the authors converted using their Eq. (5) with Cma and CNa from reference [14] (a CFD study).
- Wire-suspension interference: the paper estimates wire drag effect below 10 % of the damping for wires of 0.5 mm or less.
- Fig. 11 plots ISL free-flight, CFD and Shantz & Groves too; only wind-tunnel points are included in data.csv.
- Reynolds number is not stated in the paper per case (the tunnel total pressure is); the column is empty.
