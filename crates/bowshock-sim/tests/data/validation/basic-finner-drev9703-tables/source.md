# Basic Finner range tests, DREV-TM-9703 (stability and damping derivatives per shot)

**Split:** training

## Registry notes

* Report: Dupuis & Hathaway, DREV-TM-9703 (DTIC ADA636861). Same vehicle as the registry's `basic-finner` (ANF, 1 cal = 0.03 m; geometry copied from it, plus `cg_cal = 5.5`).
  `basic-finner/data.csv` already holds the Table VIII/IX `CD0` rows, so none is repeated here: this folder only adds the quantities that were missing there, `CNa`, `Xcp_cal`, `Cmq` and `Clp`.
* Rows: BARDAS 6-DOF maximum-likelihood fit per shot (Table VIII, "single fit"), Mach 1.06-4.47, free flight, 25 shots, fin cant 0/2/4 deg. Only fitted values are used: the digitiser
  already omitted the "held" (assumed) values of the single fits. `alpha_deg = 0`: all are small-yaw slopes at zero incidence (the fits carry cubic terms, DBSQ/ABARM of each shot is in the notes).
* `CNa` per radian on pi d^2/4. `Xcp_cal` = 5.50 - Cma/CNa (calibres from the nose, derived by the digitiser, fit errors in quadrature). `Cmq` = pitch damping including Cm_alphadot about 5.50 cal, per rad of
  qd/2V; `Clp` per rad of pd/2V. Both normalisations are INFERRED by the digitiser (report formulas, roll-rate check, slender-body magnitude), not printed in the tables.
* `reynolds`: Table V Reynolds number on L = 0.30 m, divided by 0.3 to give per metre.
* Uncertainty: the report prints PROBABLE errors (0.6745 sigma) as % of the value; the digitiser converted to absolute values (0.% taken as 0.5 %) and they are divided by 0.6745 here to get one sigma.
  The registry floors (3 % CNa, 0.1 cal Xcp, 5 % Cmq/Clp) then apply; they dominate nearly everywhere. The formal fit error understates the scatter between shots of one Mach group (Cmq 2-14 %).
* Judgement calls: (1) Table IX multiple-fit rows (cants pooled, same shots) are staged as `use=reference` to avoid scoring the same shots twice. (2) Table VII linear-theory rows are not staged
  (no errors printed, the report calls them dispersed at low yaw, Cmq sign flips, Clp wrong signs). They stay in `raw.csv`. (3) Fin cant is NOT a reason to exclude shots: the report does not call the
  canted-shot derivatives unreliable (cant produces roll, handled in the 6-DOF model; Clp is fitted with the induced roll), and Bowshock fins are uncanted, so the 2 and 4 deg shots are scored beside the 0 deg ones.
  Cant effect on CNa/Xcp is unquantified in the report: IMPORTANT if the scorecard shows a cant-ordered residual. (4) `use=reference`: DA95030101 (A01, Mach 4.425, resonance, ablation indications, DBSQ 46.6 deg2),
  DA95030111 (A11, Mach 4.473, report: possibly ablated), DA95030622 (A22, Mach 1.377, left out of all multiple fits, ABARM 8.9 deg), and the Cmq of DA95020927 (A27, Mach 2.663, -398, report: possible Magnus instability).
* Same vehicle as the training `basic-finner`: provisional split `training` (owner decides).

## Geometry gaps

Fin cant (0/2/4 deg) and the roll pins are not represented; fin section as in `basic-finner` (sharp wedge with blunt 0.08 cal trailing edge is approximated by a double wedge); tip radii 0.004 cal taken sharp.


## Split assignment

Report DTIC ADA636861 (DREV-TM-9703); the Basic Finner is a training vehicle (rule 3, same vehicle), and this report is the source of the `basic-finner` CD0 rows. Assigned by the rule of `docs/validation.md` from the category and the report number alone, before the model was run on this configuration.

---

## Original source notes of the digitiser (verbatim)

# Source: DREV-TM-9703, Basic Finner (A. D. Dupuis & W. Hathaway, 1997)

**Citation.** Dupuis, A. D. and Hathaway, W. (Arrow Tech Associates), "Aeroballistic Range Tests of the Basic Finner Reference Projectile at Supersonic Velocities", DREV-TM-9703, Defence Research Establishment Valcartier (now DRDC Valcartier), Quebec, August 1997. DTIC ADA636861; "Approved for public release; distribution unlimited" (PDF p.2); (c) Her Majesty the Queen in Right of Canada 1997. 153-page PDF; local copy `/tmp/aero-data/_pdf/DTIC_ADA636861.pdf`. URLs: https://apps.dtic.mil/sti/tr/pdf/ADA636861.pdf, https://archive.org/details/DTIC_ADA636861.

**Test.** 26 models (A01-A30; A14 fins ablated, no data) fired from a 110 mm smooth-bore gun through the 230 m, 54-station orthogonal spark-shadowgraph DREV Aeroballistic Range, air conditioned, ~20 C, ~45 % RH, Mach 1.05-4.5, fin cants 0/2/4 deg. Data reduced with BARDAS: (a) linear theory (Table VII), (b) fixed-plane 6-DOF maximum-likelihood fit per shot (Table VIII, "single fit"), (c) simultaneous 6-DOF fit of 2-4 shots grouped by Mach number (Table IX, "multiple fit"; 8 groups). Shots DA22 (DA95030622) and DA01 (DA95030101) were not in any multiple-fit (transonic extreme / resonance).

## Tables transcribed (PDF page numbers; printed page = PDF page - 13)
| Table | PDF page | Content | Rows used |
|---|---|---|---|
| II | 37 | physical properties/roll pins per shot | roll pins yes/no |
| III | 38 | measured fin cant per model | cant |
| IV | 39-40 | model <-> nominal cant <-> mid-range Mach | shot-to-model map |
| V | 41 | air density, speed of sound, Reynolds number (length) per shot | `reynolds` |
| VII | 43 | linear-theory coefficients per shot (25 shots) | CD0, CNa, Cma, Cmq, Cnpa |
| VIII | 44-47 | 6-DOF single fit per shot (25 shots), with probable errors | CA(CX0), CNa, Cma, Cmq, Cnpa, Clp, Cld |
| IX | 48-49 | 6-DOF multiple fit, 8 Mach groups, with probable errors | CA, CNa, Cma, Cmq, Cnpa, Clp |
| X | 50 | Cl_delta*delta and Cl_delta per rad (16 canted shots) | Cl_delta_per_rad |

Transcribed **by eye from page renders** (pypdfium2, scale 2.5-3.4, cropped; the OCR text layer is scrambled). Tables are clean typewriter print; every number was read twice (full-page and cropped zoom). Nothing digitised from plots. Figures 9-17 and Appendix B (spin rate and angle histories) were not digitised.

## Column assignment (verified, not assumed)
Table VIII header (PDF p.44): row 1 = `DBSQ CX CNa CYpa Cma Cmq CZga3 CYga3 Clga2 Clp CNda Cmda`, row 2 = `ABARM CX2 CNa3 Cnpa Cma3 Cmq2 Cmga3 Cnga3 Cnsm Cld CNdB CmdB`; percent probable errors in parentheses beneath each value. Table IX has three lines per group (line 2 = ABARM CX2 CNa3 Cnpa Cma3 ... CmaM; line 3 = CX4 CNa5 Cnpa3 Cma5 Cmq4 Cmga ... **Clp** CnsM). Magnus Cnpa sits on line 2 of every entry (under the "CYpa/Cnpa" header), Clp on line 3 (Table IX) / line 1 (Table VIII). Nomenclature (PDF pp.12-13): Cnpa = Magnus moment coefficient (slope), Cmq = pitch damping moment, Clp = roll damping moment, Cld = roll moment from fin cant, DBSQ = mean squared yaw (deg^2), ABARM = max angle of attack (deg).
Physical checks: CNa 7.7-18.8 /rad, Cma -7.3 to -54.8 /rad (about 5.5 cal), Cmq -150 to -505, Clp -11.7 to -29; CP = 5.5 - Cma/CNa = 8.35 -> 6.51 cal (Mach 1.08 -> 4.3), consistent with literature; Cld/|Clp| reproduces the spin rate quoted by the report (DA22: 0.925/28.986 -> 122 deg/m vs "approximately 125 deg/m").

## Conventions
- CNa, Cma per rad; Magnus Cnpa per rad (of alpha) and per unit p-hat; moments about 5.50 cal from nose (positive nose-up); Xcp = 5.50 - Cma/CNa (positive aft, calibres from nose) derived by me.
- Cmq (damping coefficient that includes Cm_alpha_dot; "CMq" of the report) and Clp: the report does not state the rate normalisation in the tables. Inferred **qd/2V and pd/2V**: (i) the report's own damping formulas [1]-[2] (PDF pp.28-29) carry the factor (k2^-2/2) on CMq, which corresponds to the d/2V basis; (ii) Cld/|Clp| with the 2V form reproduces the report's measured roll rates; (iii) slender-body magnitude -2*sum(CNa_i (dx/d)^2) ~ -300. [INFERENCE - the d/2V convention is not printed in a table caption.]
- CA rows = CX (axial force coefficient at zero yaw, called CX0/"Cxo" in the text); CD0 approx CX0 (positive = drag). Rows labelled CD0 are only from linear theory (Table VII).
- `alpha_deg` is 0 for all rows (derivative/zero-yaw quantities). The yaw level is given as DBSQ/ABARM in the notes. `reynolds` is based on model length L = 0.30 m, per shot (Table V); for multiple-fit rows it is the mean of the group's shots.
- Mach = mid-range Mach (single fits) or average mid-range Mach of the group (multiple fits). Single-fit Mach in Table VIII differs by 0.001-0.003 from Table VII.

## Quantities in data.csv (372 rows)
CD0 (25, linear theory), CA (33), CNa (53), Xcp_cal_from_nose (52), Cmq (51), Clp (23); extras: Cma (58), Cnpa (45, Magnus), Cl_delta_cant_total (16; Cl_delta*delta, rolling shots only), Cl_delta_per_rad (16; Table X). Row notes say `TableVII linear-theory`, `TableVIII 6DOF SINGLE-FIT` or `TableIX 6DOF MULTIPLE-FIT`; filter by this prefix. Each note gives shot number, model (A##), nominal fin cant, whether roll pins were read, and DBSQ/ABARM. For canted shots with fitted Clp the note gives a derived steady roll rate p/V in deg/m (= 2 Cld/(|Clp| d); my calculation). Report-quoted roll rates are only approximate (65 deg/m at 2 deg cant, 125 deg/m at 4 deg cant near Mach 1.25-1.4; Sect. 7) - spin histories are plotted in Appendix B, not tabulated and not digitised.

## Multiple-fit groups (Table IX; use these as the primary data)
| Mach | shots (model, cant) |
|---|---|
| 1.077 | DA95022230 (A30,4), DA95022010 (A10,0), DA95022219 (A19,2) |
| 1.293 | DA95022009 (A09,0), DA95030613 (A13,2) |
| 1.832 | DA95021318 (A18,2), DA95021529 (A29,4), DA95021308 (A08,0) |
| 2.375 | DA95021328 (A28,4), DA95020907 (A07,0), DA95021317 (A17,2) |
| 2.718 | DA95020916 (A16,2), DA95020906 (A06,0), DA95020927 (A27,4) |
| 3.147 | DA95030603, DA95022205 (A03/A05,0), DA95022726 (A26,4), DA95022215 (A15,2) |
| 3.734 | DA95022702 (A02,0), DA95022712 (A12,2), DA95030121 (A21,4) |
| 4.300 | DA95031523 (A23,4), DA95030111 (A11,2) |

Roll/cant of each shot (Tables II-IV): 0 deg - A10 A09 A08 A07 A06 A03/A05 A02 A01; 2 deg - A19 A13 A18 A17 A16 A15 A12 A11; 4 deg - A30 A22 A29 A28 A27 A26 A21 A23. Roll pins unreadable for A01 and A23 (so no roll data; Table II "NO"). The shot-to-model map is mine (matching Table VII/VIII Mach to Table IV mid-range Mach); it was checked against Table X (Cl_delta*delta equals Table VIII Cld for every canted shot, e.g. A22 0.92464/0.925, A29 0.75968/0.760). Shots DA95030603 and DA95022205 (both Mach 2.97, 0 deg cant) cannot be told apart between A03 and A05.

## Uncertainty and accuracy
- `uncertainty` = the **printed probable error of fit** (percent of the coefficient, printed to the nearest percent) converted to absolute value. "0.%" is printed for well-determined coefficients; I used 0.5 % of the value as an upper bound for these. This is the formal statistical error of the maximum-likelihood fit (probable error, i.e. 0.67 sigma), not a systematic accuracy. Trajectory-fit probable errors: ~0.7 mm downrange, 0.4 mm swerve, 0.08 deg angular, 1.5 deg roll (report p.11).
- Xcp uncertainty = Cma and CNa percent errors added in quadrature (correlation ignored; true error likely smaller).
- Table VII rows have no printed errors (blank); scatter shows the true level: CNa 6.9-22.3 within one Mach group, Cmq positive 418.7 at Mach 1.38, Cnpa from -407 to +1139. The report itself calls these dispersed at low yaw and says the linear-theory Clp is irrelevant (it does not fit for the roll moment due to cant), so **Table VII Clp is deliberately omitted** (values were 13.7, -9.1, 3.4, -24.7, 32.3, -35.4, ... with wrong signs).
- The report states single and multiple fits agree very well for Cma, Cnpa and Clp and that Cmq has higher scatter (single-shot Cmq probable errors 2-14 %); the Mach-2.4 multiple-fit Cmq (-306.5) departs from the trend according to the report (p.13), and shot DA27 (A27, Mach 2.66) shows Cmq -398 with possible Magnus instability.

## Caveats and omitted entries
1. Held (*) coefficients are NOT included (they are assumed values, not measurements): single-fit CNa held at 18.50 (DA95022230), 11.80 (DA95021529, DA95021308), 9.00, 8.00; Cmq held at -320.0, -500.0, -330.0, -300.0, -250.0 etc.; Clp held at -18.200, -24.000, -22.400, -18.300, -16.700, -13.300, -13.000, -12.000, etc.; Cnpa held at -320.00, -36.00, -24.00, -23.00, -20.00, -14.00, -13.00. Table IX Cnpa at 1.077 is held 0.00 (report: "multiple fit at 1.05 did not detect any Cnpa"). DA95022219 Cnpa = 0.92 is printed "(-)" (solved but probable error > 100 %, undetermined) and is omitted. The Clp of DA95022010 is held -18.200.
2. Cmq includes Cm_alpha_dot (pitch-damping sum); normalisation inferred (see above).
3. Single-shot fits can have large percent errors (e.g. CNa 10 % at DA95021328, Cmq 11-14 % at Mach 1.06-1.25 and 2.35); the transonic peak near Mach 1.25-1.4 for CNa/Cma/Cmq was not sampled well (no round flew between 1.377 and 1.799 - rows exist at 1.799-1.850 only).
4. Shot DA95030101 (A01, Mach 4.425, DBSQ 46.6 deg^2, ABARM 11.2 deg) flew in resonance and showed fin-ablation indications; its CNa (8.97) lies above the trend. Shots DA95030111 and DA95030101 are marked by the report as possibly ablated; DA14 gave no data. Fins at ~Mach 4.4-4.5 may have lost sharp leading edges.
5. Magnus Cnpa is large and Mach-dependent (about -330 at Mach 1.3, -35 at 1.8, -9 to -14 at Mach 4.3-4.5, per report p.13); the multiple fits pool 0/2/4 deg cant shots, the report states it is well determined above Mach 1.8 and not detected at Mach 1.08.
6. The report text and nomenclature say the Magnus moment is "Cnpa" while Table VIII also prints "CYpa" (Magnus force); CYpa is 0.00 (held) in every entry and is not transcribed.
7. Peer note in /tmp/aero-research/part-data.md quotes the same Table IX rows; my reading matches exactly for CNa/Cma/Cmq/Clp. The peer's remark that Cmq has "33 %" error at Mach 3.73 is wrong: that 33 % is the printed error of CXM (axial-force Mach slope); Cmq error there is 1 %. The peer also described the cone as "20 deg"; the half-angle is 10 deg (included 20 deg).
8. Not transcribed: Table VI (linear-theory parameters), CmaM/CXM Mach-slope terms, Cma3 (cubic) except where noted here: Table IX Cma3 = -90.425 (3.734), -93.319 (4.300); single-fit Cma3 -95.15 (DA95030121), -90.00 held, -93.13 (DA95030111), -50.00 held; CX2 and CmaM values also available in the PDF but excluded from data.csv.
