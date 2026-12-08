# Basic Finner high-Mach axial force, DREV-TM-9703 Table IX

**Split:** training

* Report: Dupuis, A. D. and Hathaway, W., "Aeroballistic Range Tests of the Basic Finner Reference Projectile at Supersonic Velocities", DREV-TM-9703, Defence Research Establishment Valcartier, August 1997. DTIC ADA636861; https://archive.org/details/DTIC_ADA636861 (PDF https://apps.dtic.mil/sti/tr/pdf/ADA636861.pdf).
* Vehicle: Army-Navy Basic Finner, geometry.toml copied from `basic-finner-drev9703-tables` (see its `geometry.md`: 10 deg half-angle cone nose, cylinder 10 cal total, four square 1 cal fins flush with the base, 1 cal = 0.03 m). Fin cant 0/2/4 deg and roll pins not represented.
* Transcribed (tabulated, nothing digitised): Table IX (PDF p.49, 6-DOF multiple fit, groups Mach 3.734 and 4.300) column `CX`; Table VIII (PDF pp.46-47) `CX` for DA95022702 and DA95030101. Each number checked against a page render (pg.py, scale 2.2); the text layer agrees.
* Quantity: `CD0` = CX0, the zero-yaw axial force coefficient on the reference area pi d^2/4 (d = 0.03 m), BASE INCLUDED (free flight, whole-body axial force); CD0 = CX0 at zero yaw (the fits carry the yaw-squared term CX2 separately). alpha_deg = 0. Report gives CX at DBSQ/ABARM listed in notes.
* `reynolds`: Table V Reynolds number on L = 0.30 m (group mean) divided by 0.3, per metre (same convention as `basic-finner-drev9703-tables`).
* Uncertainty: printed probable error of fit is "0.%" for both groups; taken as 0.5 % of the value (an upper bound) = 0.00154 and 0.00136. This is the formal fit error; the registry floor (0.005) dominates. The pooled fit mixes cants 0/2/4 deg (the report gives no cant dependence of CX); shot-to-shot CX spread within group is 0.308-0.310 (Mach 3.7) and 0.257-0.285 (Mach 4.1-4.5, Mach varies strongly).
* Not duplicated: Table IX rows for Mach 1.077-3.147 are in `basic-finner` (CD0, reference) and the Table IX CNa/Xcp/Cmq/Clp rows of Mach 3.734 and 4.300 are already in `basic-finner-drev9703-tables` (reference). Table IX gives no other new group above Mach 3. Table IX also lists CNa, Cma, Cmq, Clp, Cnpa; not repeated here.
* Judgement calls / `use=reference`: the two pooled rows are scored. The single-fit A02 row (Mach 3.682) is the same shot as part of the 3.734 group (not independent) and the A01 row (Mach 4.425) flew in resonance (DBSQ 46.6 deg2), possibly with fin ablation: both reference only. Other single-fit CX rows above Mach 3 (A12, A21, A23, A11) belong to the pooled groups and are not repeated; A11 (Mach 4.473, CX0 0.257) is flagged by the report as possibly ablated, so the 4.300 group is slightly uncertain.
* Geometry gaps: blunt 0.08 cal trailing edge approximated by the double wedge; 0.004 cal tip radii taken sharp.

## Split assignment

Assigned by the rule in docs/validation.md ("The split"), from the report number, the quantity and the Mach range alone, before the model was evaluated on this configuration: step 1, the vehicle is the Basic Finner, a training vehicle: training, outside the alternation.
