# The apogee gap to OpenRocket and RASAero II on the seven `.ork` flights, term by term

Made 2026-12-09; the change it supports is `docs/aero-changelog.md` entry 21 (the leading edge of an airfoil fin, `crates/bowshock-sim/src/aero/fin.rs`). `--sealed` was never run and nothing was fitted.
`[INFERENCE]` marks a conclusion that is not a direct reading. "Before" is the model of commit `58229dc` (entry 20), on which the gap was measured: sections 3 and 4 are that model unless a column says otherwise.
Section 5.2 has the change and what it moved; the same tables for the current model are `docs/flight-comparison.md` §3.5, regenerated with that page. What reproduces from the repository is section 6.

## 1. Answer

1. **The two other programs agree with each other on apogee and on no single term.** Against OpenRocket the gap (+6.1 % mean) is its base drag (+5.4). Against RASAero II at 30.5 µm the gap (+5.4 % mean) is its fin drag (+4.2) and its launch lug (+1.6, three flights), while its base drag is *below* Bowshock's (−1.3). 55–83 % of the drag work of the difference is done in the coast.
2. **Where the mass is known, the measured coast sides with Bowshock, not with the other two.** Prometheus (sourced mass) and the weighed Adventurer: measured coast drag over the model's is 0.95–1.13 and 0.98–1.03 for Bowshock, 0.80–0.92 and 0.84–0.95 for RASAero II at 30.5 µm, 0.54–0.82 for OpenRocket on Prometheus. Coasting each program's drag from Prometheus's *logged* state after burnout: Bowshock −1.6 %, RASAero II −6.0 %, OpenRocket −8.8 % against the logged apogee. Hyperion decides nothing on level (unknown mass, air brakes on board): Bowshock's coast fits at the file's mass, RASAero II's if the rocket flew 17 % heavy.
3. **The other programs' better apogee on these flights is a cancellation** `[INFERENCE]`: half a second after burnout the model is 18.6 % (Hyperion) and 5.1 % (Prometheus) faster than the log, and the three programs' peak speeds agree with each other (Hyperion: measured 897 ft/s; OpenRocket 1014, RASAero II 1036, Bowshock 1061; Bowshock against RASAero II −3.9 to +2.0 % over the seven); the two with more coast drag lose that excess again. Whatever Hyperion weighed (file mass to +21 %), Bowshock's coast from the logged state ends +1.1 to +5.5 % high; its scored error is +18.2 %.
4. **Term by term against measured data:**
   * base: free-flight base pressures put RASAero II 26–51 % low, OpenRocket 33–82 % high, Bowshock within 10 %;
   * plate fins (square/rounded): RASAero II charges 0.85–2.1 × the frontal area of the edges and nothing for the surface; as `Square` it is twice Hart's free-flight fin increment, Bowshock is 14–28 % above it;
   * thin sharp or airfoil fins: RASAero II charges about twice flat-plate friction; the Arcas tunnel increments are nearer RASAero II (+36 to −5 %) than Bowshock (−26 to −53 %). **The data conflict here** (Hart one way, Arcas the other);
   * lug: RASAero II's is 8–13 × Bowshock's and OpenRocket's; no measurement exists (*after this note, changelog 28: one coarse measurement of a lug exists, 3 discs, between the two; measured cylinders on a wall, RAE TM Aero 1538, put the rail buttons these lugs stand for at 0.5–1.0 on height × diameter*);
   * round leading edge of an airfoil fin: two NPL tunnel reports show the cylinder-based rise Bowshock (and OpenRocket) charge is 3–10 × too large even on the nose circle, and Bowshock charged it on the whole thickness.
5. **Decision.** The gap is a documented difference, not a Bowshock deficit: no change that closes it is supported. One change is supported, goes the other way, and was made (entry 21): the leading-edge term of an `Airfoil` fin on its nose circle (Barrowman's own equation; Graham R&M 3465 and Wilby CP 921 below Mach 1, Heitmeyer NACA RM A54A04 above it, which was added to the registry as training to decide the supersonic part). Registry and training flights are identical; the holdout went from 9.83 % / +7.41 % to 10.13 % / +7.73 % (Hyperion +18.2 → +21.4, Prometheus −0.2 → +3.4), evaluated once and disclosed. It gives Prometheus's logged Mach shape (ratio level at 1.04–1.08 where it fell 1.02 → 0.95) and widens the gap to the other programs to +7.2 % / +6.4 %.
6. **What the data cannot decide**, and the measurement that would, is in section 5.3 (thin-fin friction level, rail guides, the flown mass).

## 2. What was run

* **RASAero II 1.0.2.0** in the VM. `tools/compare-rasaero/vm/drive.py --aero` opens the Aero Plots window and writes File > Export > To CSV File (Mach 0.01–25, α 0/2/4°, CD power-off and power-on; sea level). The export has **no component split**, so each of the seven headline files (30.5 µm) was run with variants and differenced: no lug, fins 0.1 mm thick, no fins, no fins and zero roughness, 0.1 mm fins and zero roughness, and the bare body with a nozzle exit as wide as its base (RASAero II's power-on Cd removes base drag in proportion to the exit area: checked, 0.00995 for an area ratio of 0.18195 and 0.0547 for 1.0, so that file's power-off minus power-on is the base drag). 52 tables for the seven flights, 26 for training geometries (section 4), trimmed to `tools/flight-comparison/rasaero-aero.csv` (label, Mach, Cd off, Cd on).
* **OpenRocket 23.09** through `tools/openrocket-harness`, whose per-component table has every 0.1 of Mach. **A component's row in that table is one instance** (one fin of a fin set, one rail button): the harness writes the count as `instances`, and the rows times their counts sum to the rocket's row. Earlier pages read a fin set's row as the set: OpenRocket's three fins are 0.054 of Cd on Hyperion at Mach 0.3, not 0.018, and Bowshock's fin term is 1.3–1.6 × OpenRocket's there, not four to six times.
* **Bowshock**: `flight_comparison gap` (terms, walks, coast-log table) and `gap-data` (measured comparisons); `Aero::fin_drag_parts` splits the fin term.
* Conditions: static tables at ISA sea level, α = 0. OpenRocket against Bowshock at the `.ork`'s finishes (like-for-like inputs of `decompose`); RASAero II against Bowshock at 30.5 µm on the scorecard's flight (the pair of `rasaero-ork`).

## 3. Cd by term and the apogee each term carries (before entry 21)

### 3.1 Cd by term, mean of the seven rockets

Body = friction + nose/boat-tail pressure. Per flight, for the current model: `<workdir>/gap.md` of `tools/flight-comparison/run.sh`.

| Mach | program | body | base | fins | lugs | total |
|---|---|---|---|---|---|---|
| 0.3 | OpenRocket | 0.285 | 0.125 | 0.079 | 0.003 | 0.493 |
| 0.3 | Bowshock, file finishes | 0.288 | 0.073 | 0.114 | 0.002 | 0.477 |
| 0.3 | RASAero II 30.5 µm | 0.253 | 0.052 | 0.193 | 0.017 | 0.516 |
| 0.3 | Bowshock 30.5 µm | 0.246 | 0.077 | 0.102 | 0.002 | 0.426 |
| 0.5 | OpenRocket | 0.280 | 0.145 | 0.085 | 0.003 | 0.513 |
| 0.5 | Bowshock, file finishes | 0.283 | 0.074 | 0.115 | 0.002 | 0.474 |
| 0.5 | RASAero II 30.5 µm | 0.252 | 0.052 | 0.151 | 0.017 | 0.472 |
| 0.5 | Bowshock 30.5 µm | 0.243 | 0.077 | 0.103 | 0.002 | 0.425 |
| 0.7 | OpenRocket | 0.273 | 0.175 | 0.096 | 0.004 | 0.547 |
| 0.7 | Bowshock, file finishes | 0.276 | 0.075 | 0.118 | 0.002 | 0.471 |
| 0.7 | RASAero II 30.5 µm | 0.237 | 0.065 | 0.144 | 0.017 | 0.464 |
| 0.7 | Bowshock 30.5 µm | 0.238 | 0.078 | 0.106 | 0.002 | 0.424 |
| 0.9 | OpenRocket | 0.265 | 0.215 | 0.130 | 0.004 | 0.613 |
| 0.9 | Bowshock, file finishes | 0.272 | 0.076 | 0.125 | 0.002 | 0.475 |
| 0.9 | RASAero II 30.5 µm | 0.215 | 0.086 | 0.151 | 0.017 | 0.469 |
| 0.9 | Bowshock 30.5 µm | 0.235 | 0.080 | 0.113 | 0.002 | 0.430 |

(Bowshock at the 20 µm headline: 0.404, 0.403, 0.403, 0.410.) Other program over Bowshock at the same finish, range over the seven rockets:

| | Mach | body | base | fins | lugs | total |
|---|---|---|---|---|---|---|
| OpenRocket | 0.3 | 0.98–0.99 | 1.41–2.57 | 0.62–0.74 | 1.0–3.1 | 1.01–1.06 |
| | 0.7 | 0.98–0.99 | 1.83–3.51 | 0.75–0.93 | 1.0–3.2 | 1.12–1.21 |
| | 0.9 | 0.86–0.99 | 2.19–4.23 | 0.79–1.45 | 1.0–3.3 | 1.21–1.45 |
| RASAero II | 0.3 | 0.93–1.08 | 0.60–0.85 | 1.68–2.56 | 8.4–12.8 | 1.17–1.35 |
| | 0.7 | 0.89–1.04 | 0.74–1.03 | 1.11–1.62 | 7.7–11.6 | 1.02–1.17 |
| | 0.9 | 0.83–0.96 | 0.96–1.35 | 1.05–1.72 | 7.2–10.8 | 1.01–1.18 |

Three per-flight examples at Mach 0.5 (body | base | fins | lugs | **total**):

| flight (fin section) | OpenRocket | Bowshock, file | RASAero II 30.5 | Bowshock 30.5 |
|---|---|---|---|---|
| Hyperion (airfoil) | 0.267 \| 0.152 \| 0.066 \| 0.004 \| **0.489** | 0.270 \| 0.077 \| 0.089 \| 0.004 \| **0.439** | 0.249 \| 0.055 \| 0.135 \| 0.029 \| **0.468** | 0.235 \| 0.083 \| 0.079 \| 0.004 \| **0.400** |
| UND 2023-03-05 (square) | 0.259 \| 0.152 \| 0.081 \| 0 \| **0.493** | 0.263 \| 0.078 \| 0.112 \| 0 \| **0.453** | 0.244 \| 0.055 \| 0.136 \| 0 \| **0.434** | 0.229 \| 0.084 \| 0.102 \| 0 \| **0.415** |
| Itzamna (rounded) | 0.426 \| 0.102 \| 0.061 \| 0.016 \| **0.605** | 0.431 \| 0.034 \| 0.092 \| 0.005 \| **0.562** | 0.262 \| 0.036 \| 0.150 \| 0.062 \| **0.510** | 0.283 \| 0.043 \| 0.072 \| 0.005 \| **0.403** |

What RASAero II's terms look like from its outputs (its code was not read):

* **Base**, on the base area: 0.0547 to Mach 0.55, 0.068 at 0.7, 0.079 at 0.8, 0.090 at 0.9, 0.107 at 0.95, 0.132 at 1.0, the same for bodies of fineness 11 to 20; scaled by the area ratio for a boat-tail (Itzamna 0.0365).
* **Fins of a `Square` or `Rounded` section**: 0.1 mm fins add 0.002–0.010 of Cd, at 30.5 µm and at zero roughness alike. The whole fin drag is a coefficient on the frontal area of the edges `n t b`: square 2.1 at Mach 0.3, 1.35 at 0.5–0.7, 1.5 at 0.9 (UND fins, the same at 47° and 65° of sweep); rounded 0.85 (Adventurer, Hart). There is no friction term and no sweep in it.
* **Fins of its NACA section** (Hyperion, Prometheus): 0.1 mm fins already add 0.092–0.099 at zero roughness (2.0–2.7 × a smooth turbulent flat plate of that wetted area `[INFERENCE: hand arithmetic]`) and 0.122–0.152 at 30.5 µm (1.7–2.3 × Bowshock's fin friction at that roughness); thickness adds 0.008–0.010. The same level for its double wedge (Arcas: 0.106–0.115, 1.8–2.1 × Bowshock's fin term).
* **Lug**: `CdA = 4.5 d²` for a lug of diameter `d` (5.7 × its frontal disc), independent of length and Mach: 0.029 (10 mm lug, Hyperion and Prometheus), 0.062 (16 mm, Itzamna).
* **Roughness** 30.5 µm against zero: body +0.035 to +0.057 of Cd (+13 to +20 %).

### 3.2 The apogee each term carries

Each term (or group) of the other program is put in Bowshock's drag table in turn and the flight flown (`walk`). Percent of the other program's apogee; + = Bowshock is higher because of the term.

| flight | BS − OR | base | fin edges | fin friction | body | lugs | not the static Cd | BS − RASAero II | fins | lugs | base | body | not the static Cd |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| hyperion-ii | +10.3 | +8.5 | +2.3 | −2.3 | −0.3 | 0.0 | +2.0 | +8.0 | +4.7 | +2.5 | −1.2 | +0.3 | +1.7 |
| itzamna-lonestar-2026 | +7.5 | +6.4 | +1.4 | −2.6 | −0.3 | +1.0 | +1.7 | +6.9 | +5.5 | +6.0 | +0.2 | −2.8 | −2.1 |
| und-2023-03-05 | +5.5 | +6.3 | +0.2 | −2.8 | −0.3 | 0.0 | +2.1 | +5.7 | +5.0 | 0.0 | −2.2 | +1.2 | +1.7 |
| und-2023-04-02 | +3.2 | +4.0 | +0.2 | −2.5 | −0.2 | 0.0 | +1.8 | +4.9 | +4.4 | 0.0 | −2.2 | +1.1 | +1.6 |
| und-2024-fullscale | +3.4 | +4.0 | +0.1 | −2.2 | −0.2 | 0.0 | +1.7 | +3.4 | +2.6 | 0.0 | −1.3 | +1.0 | +1.1 |
| und-2024-scale | +0.1 | +1.0 | 0.0 | −1.1 | −0.1 | 0.0 | +0.3 | +3.4 | +3.0 | 0.0 | −0.4 | +0.1 | +0.6 |
| wert-prometheus-2022 | +12.8 | +7.8 | +1.7 | −2.4 | −0.2 | 0.0 | +5.9 | +5.7 | +4.0 | +2.5 | −1.7 | +0.6 | +0.3 |
| **mean** | **+6.1** | **+5.4** | +0.9 | −2.3 | −0.3 | +0.1 | +2.2 | **+5.4** | **+4.2** | +1.6 | −1.3 | +0.2 | +0.7 |

* "Not the static Cd": for OpenRocket, Bowshock's exhaust credit, its thrust rise with altitude and the atmosphere; for RASAero II, its own motor file, power-on Cd, atmosphere and integrator. Bowshock flown on RASAero II's whole table lands within −2.2 to +1.7 % of RASAero II's own apogee, so the static table is the difference.
* **Coast share.** The drag work of the differences along Bowshock's flight (`∫ ΔCd q A v dt / m g`) is 55–80 % in the coast against OpenRocket and 60–83 % against RASAero II (Hyperion, RASAero II's fins: 62 m of height while burning, 271 m coasting).
* Against OpenRocket the fins cancel inside: its fin friction, taken at the rocket-length Reynolds number and roughness limit, is 35–43 % below Bowshock's on the chord (−2.3 %); its leading-edge term (the same rule, at the free-stream instead of the normal Mach number) is larger (+0.9 %).

## 4. Each differing term against measured data

### 4.1 Base (carries +5.4 % against OpenRocket, −1.3 % against RASAero II)

`−Cp_b` on the base area of the finned free-flight bodies of fineness 11 (Hart C and Peck A, `docs/research/base-drag.md` §3) against the three laws; RASAero II's from its run of Hart's body (`gap-data`):

| Mach | measured (Hart C, Peck A) | Bowshock | RASAero II | OpenRocket |
|---|---|---|---|---|
| 0.70 | 0.117, 0.139 | 0.125 | 0.068 | 0.184 |
| 0.80 | 0.117, 0.134 | 0.127 | 0.079 | 0.203 |
| 0.90 | 0.124, 0.137 | 0.127 | 0.090 | 0.225 |
| 0.95 | 0.144, 0.152 | 0.148 | 0.107 | 0.237 |

RASAero II is 26–51 % below the measurements, OpenRocket 33–82 % above, Bowshock within 10 %. RASAero II's total for Hart's finless body is 0.196–0.199 against the measured 0.225–0.231 (Bowshock 0.226–0.231). **Favours Bowshock.** The two other programs differ from each other by a factor 2.2–2.8 on this term.

### 4.2 Fins (carry +4.2 % against RASAero II; −1.4 % net against OpenRocket)

**(a) Plates with blunt edges.** Hart, [NACA RM L52E06](https://ntrs.nasa.gov/citations/19930087048): the same 5 in body in free flight without and with four 0.091 in fins (rounded leading edge, square trailing edge, 45° sweep); training data.

| Mach | measured increment | Bowshock (`square`) | RASAero II `Square` | RASAero II `Rounded` | RASAero II, 0.1 mm fins |
|---|---|---|---|---|---|
| 0.70 | 0.104 | 0.133 | 0.239 | 0.111 | 0.006 |
| 0.80 | 0.107 | 0.133 | 0.215 | 0.102 | 0.006 |
| 0.90 | 0.116 | 0.132 | 0.191 | 0.093 | 0.005 |

Bowshock is 14–28 % above the measured increment; RASAero II 65–130 % above as `Square` and −20 to +7 % as `Rounded`. The fins also lower the base suction by 0.03–0.04 (Hart A against C), so the fins' own drag is 0.14–0.15 `[INFERENCE]`: Bowshock is then 7–10 % low, RASAero II `Square` still 30–67 % high. The four UND rockets are `Square` in their files, where RASAero II's fin term is 0.136–0.27 against Bowshock's 0.10–0.16. Published sections say the square rule is an upper bound as it is (Hoerner ch. III: a blunt face reattaches beyond `c/t` 2.5; Estes TR-11: Bowshock's square fin +44 %, its rounded −31 %; `docs/research/aero/lit-drag.md` app. D). **Favours Bowshock over RASAero II's `Square`.**

**(b) Thin sharp or airfoil fins; fin-body interference.** Arcas half-scale models, [NASA TN D-4013](https://ntrs.nasa.gov/citations/19670020050): axial force without the base, four double-wedge fins off and on; training data.

| model, Mach | measured increment | Bowshock | RASAero II |
|---|---|---|---|
| short, 0.6 / 0.8 / 0.9 | 0.078 / 0.099 / 0.156 | 0.058 / 0.056 / 0.055 | 0.106 / 0.112 / 0.115 |
| long, 0.6 / 0.8 / 0.9 | 0.097 / 0.118 / 0.181 | 0.058 / 0.056 / 0.055 | 0.106 / 0.112 / 0.115 |

Below Mach 0.9 RASAero II is +36, +13, +9, −5 %; Bowshock −26, −43, −40, −53 % (the known open issue of `accuracy.md` §7). RASAero II's NACA fins on Hyperion and Prometheus are of this kind (twice flat-plate friction). Against it: Hart above; Hoerner's junction drag is negative below `t/c` 8 %; Stoney (NASA TR R-100) found the interference "essentially zero" for thin fins; the Arcas fins sit on a boat-tail with open anchor slots when off; and on Prometheus at its sourced mass RASAero II's total is 8–20 % above the logged coast (4.5). **Undecided: one configuration each way.**

**(c) Violent Agreement** (coast Cd on RASAero II's own page; training): measured 0.22–0.24 at Mach 0.55–0.85; fully turbulent Bowshock 0.30–0.32, fully turbulent RASAero II at zero roughness 0.325–0.33. Both are a third high: the rocket was polished and partly laminar. It says nothing on fins.

### 4.3 Lug, rail guides, joints (carry +1.6 % against RASAero II: Hyperion +2.5, Itzamna +6.0, Prometheus +2.5)

* The three files model their rail guides as a 10 or 16 mm "launch lug". Bowshock and OpenRocket charge the two of them 0.0035–0.005 (Bowshock: 0.34 on the frontal disc of each), RASAero II 0.029–0.062 (5.7 on one disc; 2.9 each if it counts two, as `accuracy.md` §6 says it does).
* Published: a blunt cylinder in axial flow is 0.8–1.0 on its frontal area (Hoerner ch. III), a third of RASAero II's value, at full free-stream dynamic pressure; two 1515 rail buttons are 0.008–0.024 on a 6 in rocket from the excrescence coefficients (Hoerner ch. V; Young & Paterson, AGARDograph 264; `base-drag.md` §5) `[INFERENCE: arithmetic]`. No drag of a lug or button was ever measured on a rocket body.
* So the real hardware is probably worth 0.005–0.02 more than Bowshock's lug and less than RASAero II's: 0.5–2 % of apogee on these three flights `[INFERENCE]`. Joint steps and screws are another 2–4 % of Cd (`base-drag.md` §5); neither program has them. **No measurement decides it.**
* *Added with changelog 28.* Two measurements were found afterwards. (1) Rail buttons: circular cylinders standing on a wall under a turbulent boundary layer (Gaudet & Winter, RAE TM Aero 1538, Mach 0.2–2.8; registry `gaudet-winter-rae-tm1538-cylinders`): 0.35–0.8 on height × diameter at Mach 0.2 from a fifth of the layer to the whole of it, 1.2 in the free stream. Two 1010 buttons (8 × 11 mm) are then 0.9–1.4 cm² of drag area and two 1515 buttons 2–3 cm², against the 0.27–0.7 cm² Bowshock charges the drawn 10 and 16 mm lugs and the 4.5–11.5 cm² RASAero II charges them `[INFERENCE: arithmetic]`: the real hardware is 0.004–0.013 of Cd above Bowshock's lug on these three rockets, as estimated above, and a fifth to a quarter of RASAero II's. (2) A lug: DeMar's NARAM-37 report (1995, a teaching tunnel) reads 3 ± 0.9 frontal discs for a 1/8 in × 2 in lug on a BT-20 model, with the lug's tripping of the model's boundary layer in it (registry `demar-naram37-launch-lug`, reference only): 4 × Bowshock's value for that lug, half of RASAero II's. The lug as a lug is still undecided.

### 4.4 The leading-edge compressibility of a round-nosed fin (a term inside Bowshock; OpenRocket has the same rule)

* The rule, `(1 − M²)^−0.417 − 1`, is the drag rise of a circular cylinder, which Barrowman (1967, eqs. 4-17 to 4-22) charges on the frontal area of the leading-edge circle `2 r_L b`. Niskanen (eq. 3.89), OpenRocket and Bowshock put `2 r_L = t` for the rounded slab and for the airfoil.
* **Measured.** Graham, [ARC R&M 3465](https://reports.aerade.cranfield.ac.uk/handle/1826.2/4044) (1965): an 8.4 % circular-arc section with the leading edge cut back to circles of 24 % and 36 % of the thickness, two-dimensional, Mach 0.7–1.4. Blunt less sharp, zero incidence, from its fig. 20 (read ±0.05), on the circle's frontal area:

  | Mach | 0.8 | 0.9 | 0.95 | 1.0 | 1.1 |
  |---|---|---|---|---|---|
  | measured, 24 % / 36 % circle | +0.10 / +0.17 | +0.01 / +0.10 | −0.03 / +0.06 | −0.04 / +0.08 | +0.06 / +0.11 |
  | the cylinder rule | 0.53 | 1.00 | 0.91 | 0.82 | 0.87 |

  Its summary: the high pressures at the stagnation point "are offset by low pressures generated further round on the leading edge and on the basic aerofoil itself"; the cylinder-based data-sheet increments are "considerably overestimated". Wilby, [ARC CP 921](https://reports.aerade.cranfield.ac.uk/handle/1826.2/934) (1966), a 6.5 % section with six round leading edges: "the drag does not increase with increasing leading-edge radius". (The Cranfield server returned 502; both were read from the Wayback copies of `naca.central.cranfield.ac.uk/reports/arc/rm/3465.pdf` and `.../cp/0921.pdf`: summary, text and figs. 12 and 20 of the first, summary and text of the second.)
* A symmetric four-digit section (the model's `Airfoil`, and its mass) has `r_L = 1.1019 τ² c` (NACA Rep. 460): the nose circle is 7 % of the thickness of Hyperion's and Prometheus's 3.4 % fins. Before entry 21 Bowshock charged 13 × that area with a rule that is itself 3–10 × high on the circle. On Hyperion the term is 0.011 / 0.025 / 0.054 of Cd at Mach 0.5 / 0.7 / 0.9.
* **Measured above Mach 1.** Heitmeyer, [NACA RM A54A04](https://ntrs.nasa.gov/citations/19930088084) (1954; Ames 6- by 6-foot tunnel): an unswept wing of aspect ratio 3.1 and 3 % thickness on a body, with a biconvex section and with its forward half replaced by a semi-ellipse (nose radius `0.5 τ² c`). Minimum drag on the wing area, read off its fig. 15(a) (±0.0003):

  | Mach | 1.3 | 1.4 | 1.5 | 1.6 | 1.7 | 1.9 |
  |---|---|---|---|---|---|---|
  | sharp leading edge | 0.0143 | 0.0131 | 0.0118 | 0.0109 | 0.0107 | 0.0106 |
  | round leading edge | 0.0159 | 0.0158 | 0.0152 | 0.0143 | 0.0141 | 0.0141 |
  | round − sharp, measured | 0.0016 | 0.0026 | 0.0034 | 0.0034 | 0.0034 | 0.0035 |
  | Bowshock before entry 21 (cylinder as thick as the wing, and the round-nosed wave drag) | 0.0216 | 0.0223 | 0.0228 | 0.0233 | 0.0238 | 0.0245 |
  | Bowshock, entry 21 (the nose circle of its four-digit section, and the round-nosed wave drag) | 0.0020 | 0.0019 | 0.0019 | 0.0019 | 0.0019 | 0.0019 |

  The report: "The increase in minimum drag observed at Mach numbers greater than 1.2 is related directly to the higher wave drag associated with the bow wave being detached from the round leading edges". Its second pair, with a trailing edge blunted to 0.3 t (fig. 15(b)), shows 0.0010–0.0013. Subsonically the round-nosed wing has *less* drag (0.0012–0.0023), which the report puts down to more laminar flow; if that holds above Mach 1 too the wave-drag increment is larger than the difference of the totals by up to that much `[INFERENCE]`. Either way the full-thickness cylinder is six to twenty times the measurement and the nose-circle rule within its range (low by up to 0.0016 at Mach 1.5–1.9). The pair is in the registry as `unswept-wing-nose-shape-rm-a54a04`, **training** because it decided the supersonic part of the change: the round-nosed variant's axial force was 0.72–0.73 on the body area against the measured 0.28–0.31 (rms z of the folder 25.1, mean error 78 %) and is 0.28–0.35 with the change (rms z 2.9, mean error 12 %; the sharp variant, which the change does not touch, is 12–24 % high).
* Flights: only Hyperion and Prometheus have airfoil fins (both holdout). Prometheus's logged coast Cd is level within 1 % from Mach 0.45 to 0.85 where the model rises 9 %; Hyperion's is level too and the model's ratio there is level (1.07 → 1.03).
* The rounded *slab* is not covered by these reports (its low pressures act on no forward-facing surface) and no flight tests it: the weighed Adventurer's 63° sweep leaves 0.003 of Cd in the term.
* **The data favour removing most of the term for airfoil fins, below and above Mach 1** (section 5.2, made as entry 21). This lowers Bowshock's drag.

### 4.5 The coast as a whole

**(a) Logged coast drag over each model's** (`Cd_eff / Cd_model × m_model / m_file`, the ratio of drag decelerations at the same speed and density; before entry 21):

| flight, Mach | measured Cd_eff | / OpenRocket | / RASAero II 30.5 µm | / Bowshock, file finishes | / Bowshock 30.5 µm | / Bowshock 20 µm |
|---|---|---|---|---|---|---|
| Hyperion 0.3–0.4 | 0.401 | 0.86 | 0.86 | 0.92 | 1.01 | 1.07 |
| Hyperion 0.5–0.6 | 0.407 | 0.81 | 0.87 | 0.92 | 1.01 | 1.07 |
| Hyperion 0.7–0.8 | 0.402 | 0.72 | 0.84 | 0.90 | 0.98 | 1.03 |
| Prometheus 0.3–0.4 | 0.342 | 0.82 | 0.92 | 0.86 | 1.07 | 1.13 |
| Prometheus 0.5–0.6 | 0.316 | 0.70 | 0.84 | 0.78 | 0.98 | 1.02 |
| Prometheus 0.7–0.8 | 0.311 | 0.60 | 0.81 | 0.75 | 0.93 | 0.97 |
| Prometheus 0.8–0.9 | 0.315 | 0.54 | 0.80 | 0.74 | 0.91 | 0.95 |
| Itzamna 0.3–0.4 | 0.458 | 0.77 | 0.85 | 0.81 | 1.13 | 1.20 |
| Itzamna 0.5–0.6 | 0.470 | 0.77 | 0.94 | 0.84 | 1.16 | 1.23 |

Prometheus: RASAero II and the Bowshock columns at 30.5 and 20 µm fly the sourced mass, OpenRocket and "file finishes" the `.ork`'s. Itzamna's file says 150–500 µm and its log is a GPS speed at 23–75° of tilt. UND: noise.

**(b) Mach shape** (Cd at the top bin over Cd at Mach 0.3–0.4; Prometheus from 0.4–0.5):

| | measured | OpenRocket | RASAero II | Bowshock 20 µm, before | Bowshock 20 µm, entry 21 |
|---|---|---|---|---|---|
| Hyperion, to 0.7–0.8 | 1.00 | 1.20 | 1.03 | 1.04 | 0.98 |
| Prometheus, to 0.8–0.9 | 1.01 | 1.34 | 1.05 | 1.09 | 0.98 |
| Adventurer J530-a, to 0.8–0.9 | 0.95 | – | 0.82 (zero roughness), 0.88 (10.2 µm), 0.89 (30.5 µm) | 0.95 | 0.95 |
| Adventurer J825R | 1.01 | – | the same | 0.95 | 0.95 |

**(c) The weighed airframe** (HMC Adventurer, rounded plate fins, training; measured coast Cd of two straight flights over each model, Mach 0.3–0.9): Bowshock 20 µm 0.98–1.03; RASAero II at 30.5 µm **0.84–0.95**, at 10.2 µm 0.94–1.07, at zero roughness 0.95–1.17. At no finish does RASAero II follow the Mach shape (its Cd falls 11–18 % from Mach 0.35 to 0.85, the measured 0–5 %); its sea-level table flatters it by a few percent of friction. At Mach 0.5 its fins are 0.181 at every finish (Bowshock 0.150), its bare body with the base 0.347 / 0.369 / 0.439 at 0 / 10.2 / 30.5 µm (Bowshock 0.395 at 20 µm).

**(d) Coast from the logged state** (`coast-logs/coast_from_state.py`: a point mass from the logged height, speed and path angle 0.5 s after burnout, with each program's Cd(Mach); from Bowshock's own state it reproduces Bowshock's apogee to 0.7–0.9 %). Apogee against the logged one, before entry 21 (the current model: `coast-logs/coast_from_state.md`):

| | OpenRocket | RASAero II 30.5 µm | RASAero II 10.2 µm | Bowshock, file finishes | Bowshock 30.5 µm | Bowshock 20 µm |
|---|---|---|---|---|---|---|
| Prometheus, sourced mass (16.91 kg after burnout) | −8.8 % | −6.0 % | −2.8 % | −4.5 % | −2.6 % | **−1.6 %** |
| Hyperion, file mass (18.61 kg) | −5.8 % | −4.0 % | −0.5 % | −2.4 % | −0.2 % | +1.1 % |
| Hyperion, +17 % mass | −1.9 % | −0.1 % | +3.2 % | +1.4 % | +3.6 % | +4.8 % |
| Hyperion, +21 % mass | −1.1 % | +0.7 % | +4.0 % | +2.2 % | +4.3 % | +5.5 % |

State at that time, log against Bowshock's headline flight: Hyperion 589 m and 260.8 m/s against 663 m and 309.2 m/s (+18.6 %); Prometheus 305.6 m/s against 321.1 m/s (+5.1 %).

Reading:
* **Prometheus is the one `.ork` flight with a sourced mass: every program has too much coast drag there, Bowshock least.** OpenRocket's and RASAero II's extra drag is not in the log.
* **Hyperion cannot rank the programs on level**: the coast measures `CdA/m`, its mass is unknown, it carries air brakes whose state was not logged, and its logged tilt is 10–20° off the velocity. It does bound Bowshock's coast error at +1 to +5.5 % of a +18.2 % total, and its level Mach shape is against OpenRocket's rise.
* **The weighed Adventurer** agrees with Bowshock in level and shape and is 5–16 % below RASAero II at the finish used for the seven flights.

## 5. Decision

### 5.1 The explanation (no change closes the gap, and on the evidence none should)

| what the other program has more of | apogee | which side the measurements favour |
|---|---|---|
| OpenRocket: base drag `0.12 + 0.13 M²` | +5.4 % | **Bowshock**: free-flight base pressures (OpenRocket +33 to +82 %), the weighed Adventurer, Prometheus's coast at its sourced mass (0.54–0.82; −8.8 % from the logged state), the level Mach shape of Hyperion and Prometheus; RASAero II's own base is lower than Bowshock's |
| RASAero II: square and rounded fins by the frontal area of their edges | +2.6 to +5.5 % (five flights) | **Bowshock** against its `Square` (twice Hart's increment); the weighed Adventurer (rounded) reads 5–16 % below RASAero II at 30.5 µm |
| RASAero II: airfoil and wedge fins at twice flat-plate friction | +4.0, +4.7 % (two flights) | **undecided**: Arcas favours RASAero II, Prometheus's coast at its sourced mass favours Bowshock |
| RASAero II: launch lug at 5.7 × its frontal disc | +2.5 to +6.0 % (three flights) | **none measured** when this was written; published body-drag coefficients are a third of it; the real rail guides are probably between the two programs (changelog 28: measured cylinders on a wall put the buttons at a fifth to a quarter of RASAero II's charge; one coarse lug measurement reads half of it) |
| RASAero II: base drag 0.055–0.09 | −1.3 % | **Bowshock** (RASAero II 26–51 % below the free-flight base pressures) |
| the coast drag as a whole, at 30.5 µm | +5.4 % | **Bowshock** where the mass is known (Prometheus, Adventurer); open on Hyperion |

The seven measured apogees side with OpenRocket and RASAero II because all three programs leave burnout too fast on these flights and those two then lose more in the coast `[INFERENCE from the two logs with unadjusted inertial data]`. That is the mass and boost question of `accuracy.md` §7, not a drag term.

### 5.2 The change that is supported (entry 21): the leading edge of an airfoil fin on its nose circle

* **Change** (`aero/fin.rs`): for `FinCrossSection::Airfoil` the leading-edge term is charged on `2 r_L b`, `r_L = 1.1019 τ² c`, at every Mach number. `Rounded` and `Square` are unchanged. It is Barrowman's equation with the radius the section has; Graham's increments are 3–10 × smaller still, so it remains an upper bound. Nothing was fitted. Above the drag rise it also removes a double count: the section's wave-drag integral covers everything aft of `x/c = 0.0071`, where the section is 24 % of its thickness, so the full-thickness cylinder counted three quarters of the frontal height twice.
* **Gates.**

| | before | after |
|---|---|---|
| registry, the 3437 points scored before (training and holdout) | | identical |
| new training folder `unswept-wing-nose-shape-rm-a54a04` (section 4.4), `CA_nobase`, 13 rows: rms z; mean error | 25.1; 78 % | **2.9; 12 %** |
| registry CD0 LOCO rms (`--calibrate`, training) | 0.2142 | 0.2142 without that folder; 0.2107 with it (`aero-calibration.json` re-fitted for the folder) |
| flights, training (20) | 6.54 % / +4.45 % | identical |
| flights, holdout (22), evaluated once | 9.83 % / +7.41 % | **10.13 % / +7.73 %** |
| holdout, design-file mass (seven `.ork`) | 12.8 % / +12.7 % | 13.7 % / +13.7 % |
| holdout, recorded launch weight (15) | 8.4 % / +4.9 % | identical |
| Hyperion; Prometheus | +18.2 %; −0.2 % | +21.4 %; +3.4 % |
| peak speed, holdout (4) | 6.6 % / +5.8 % | 7.0 % / +6.2 % |
| apogee intervals, aero model form, inside 68 / 90 % (all 36; holdout 16) | 0.81 / 0.94; 0.69 / 0.88 | the same |

* **Against the logs** (holdout coast Cd, looked at before and after; disclosed):

| | before | after |
|---|---|---|
| Prometheus, logged / headline model, Mach 0.35 … 0.85 | 1.13, 1.02, 1.02, 1.00, 0.97, 0.95 | 1.15, 1.04, 1.07, 1.06, 1.06, 1.08 |
| Hyperion, Mach 0.35 … 0.75 | 1.07, 1.04, 1.07, 1.05, 1.03 | 1.08, 1.06, 1.10, 1.10, 1.11 |
| coast from the logged state, headline drag: Prometheus; Hyperion (file mass) | −1.6 %; +1.1 % | +0.1 %; +2.1 % |
| seven flights, Bowshock − OpenRocket; − RASAero II | +6.1 %; +5.4 % | +7.2 %; +6.4 % |

* **For it:** three tunnel reports (two below Mach 1, one from Mach 1.3 to 1.9) and the term's own source; the model now follows the Mach shape of the one log with a sourced mass; the two WERT airframes then read alike (4–11 % more coast drag than the 20 µm model, level in Mach, Prometheus's lowest bin apart).
* **Against it:** the holdout apogee score gets 0.3 point worse; both flights move away from the measurement. Their error is made before burnout, and the term was offsetting part of it. Above Mach 1 the evidence is one unswept 3 % wing to Mach 1.9, and the drag of an airfoil-finned rocket falls most beyond it (Spaceport final: whole Cd −19 % at Mach 2, −28 % at Mach 3, −36 % at Mach 4, now 12–24 % below OpenRocket's at Mach 3–4 and 48–55 % below RASAero II's; its apogees against OpenRocket's +2.2 / +5.3 / +2.9 % → +5.5 / +8.3 / +5.8 %). A fin drawn as `Airfoil` that is really a rounded plate is under-charged by that much.
* **Also moved:** the two Spaceport rockets of `docs/openrocket-comparison.md` and `docs/rasaero-comparison.md`, which have airfoil fins (those pages were regenerated).

### 5.3 What the data cannot decide, and the measurement that would

| open | measurement that settles it |
|---|---|
| Friction-like level of thin sharp or airfoil fins on a body (Arcas says Bowshock is 0.02–0.06 of Cd low, Hart and Prometheus say not). **The section alone is decided** (`docs/aero-changelog.md` entry 29, `thin-fins.md`; NACA TN 1211, seven 6 % sections at chord Reynolds numbers of 0.7e6–1.5e6: sharp sections 1.00 times Bowshock's term, round-nosed ones 0.8, nothing near twice flat-plate friction); interference and aspect ratio are not | fins-on less fins-off axial force of a second small-fin configuration at chord Reynolds numbers of 1e6–3e6, Mach 0.3–0.9, fins on a cylinder and not on a boat-tail; or the coast of one weighed airframe flown with and without its fins' edges sharpened |
| Rail guides and lugs (0.5–6 % of apogee between the programs) | a force-balance measurement of a 1010 and a 1515 button and of a lug on a plate in a turbulent boundary layer, Mach 0.3–0.9; or two coasts of a weighed rocket, with buttons and with fly-away guides |
| Wave drag of a round-nosed fin above Mach 2, and of a swept one | minimum drag of a swept wing or fin with a sharp and a round leading edge of known radius at Mach 2–4 (RM A54A04 is unswept and ends at Mach 1.9) |
| Leading edge of a slab with semicircular edges, Mach 0.5–1 | section pressure drag of a round-edged plate of `t/c` 2–5 %, unswept; or the coast of a weighed rocket with unswept rounded fins past Mach 0.8 |
| What section the WERT "airfoil" fins really have | the fin drawing (nose radius); a plate with rounded edges should be drawn `Rounded` |
| Hyperion's and the UND rockets' level | the weighed launch mass and Hyperion's air-brake log (as `accuracy.md` §7) |

## 6. Reproduce

```sh
tools/flight-comparison/run.sh /tmp/w                       # OpenRocket harness -> /tmp/w/ref; gap.md (sections 3, 4.5 a), gap-data.md (sections 4.1, 4.2, 4.5 c), dump/
tools/flight-comparison/coast-logs/fetch-logs.sh /tmp/w/logs
(cd tools/flight-comparison/coast-logs && LFL_LOGS=/tmp/w/logs LFL_REF=/tmp/w/ref GAP_DUMP=/tmp/w/dump python3 coast_from_state.py > coast_from_state.md)   # section 4.5 (d)
BOWSHOCK_RASP_ENG="$HOME/Documents/RASAero II/rasp.eng" cargo run --release -p bowshock-sim --example scorecard -- --no-docs --compare old.json   # the gates; also --calibrate, --level3
# RASAero II's tables again (Windows VM): tools/compare-rasaero/vm/README.md, "Aero Plots tables"; tools/flight-comparison/rasaero_aero.py variants|data|collect
```

The "before" columns need the tree of `58229dc`. RASAero II's raw exports are not kept; `tools/flight-comparison/rasaero-aero.csv` is what was trimmed from them. The two ARC reports were read as scans and their figures are not digitised in the repository.

## 7. Limits

* RASAero II's terms are differences of its outputs at sea level; its rules were inferred from them, not read. Its 0.1 mm fins are not a friction term: only its total fin drag is used in the walk.
* Graham's fig. 20 was read off a scan (±0.05 on the circle's area); Wilby's figures were not digitised. Heitmeyer's fig. 15 was read off a scan (±0.0003 on the wing area); its section is a semi-ellipse with half the nose radius of the model's four-digit section, and its body is not one of the model's nose shapes (the absolute level of both variants is 12–24 % high on the sharp one).
* Hart's fins have a rounded leading and a square trailing edge: neither program's section is exact; the Arcas fins were set at the end of the tube for RASAero II (it has none on a boat-tail).
* The coast-from-state integration uses the atmosphere of the coast-log reductions (bay temperature, 6.5 K/km) and no wind; Prometheus's start height comes from integrating its Kalman speed back from the barometric apogee.
* The mass sensitivities of Hyperion (+17 %, +21 %) are illustrations of the degeneracy, not estimates of its mass.
* Not run: `--sealed`, `--calibrate-holdout`.
