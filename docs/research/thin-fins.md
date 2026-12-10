# Thin fins: the friction-like drag, decided with measured data

Open item of `docs/research/ork-gap.md` section 5.3 and `docs/research/supersonic-gap.md` ("thin fins": RASAero II charges 1.5-2.0 times Bowshock's fin friction). Prototyped in a scratch worktree at `959d094`, then **adopted as `docs/aero-changelog.md` entry 29** on the tree of `94d5a0e` (the owner's decision: the measured data decide an aero term). Sections 2 to 4 and 6 are from the prototype and unchanged; the gates of section 5 were re-run at `94d5a0e` (entry 28, the rail-button term, is in both columns). `--sealed` and `--calibrate-holdout` were not run; no sealed folder was opened.

## 1. Verdict

1. **Bowshock's friction-like term stands.** Flat-plate friction of the fin's chord, fully turbulent, times `1 + 2 t/c`, is what thin sharp sections measure at a hobby fin's Reynolds number: the five sharp sections of NACA TN 1211 (6 % thick, chord Reynolds number 0.7e6–1.5e6, Mach 0.3–0.7) average **1.00** times Bowshock's term (0.75 to 1.23 by section).
2. **RASAero II's "about twice flat-plate friction" is not in the section.** Twice flat-plate friction is 0.016–0.019 there; the highest of the seven sections measures 0.0123, the lowest 0.0067. Whatever RASAero II adds, it is not a property of a thin NACA or wedge section.
3. **One term was wrong, in the other direction, and was changed:** an `airfoil` fin was charged a cylinder's drag rise on its nose circle from Mach 0. Two measurements say a round nose adds nothing below the drag divergence. It is now charged only from the drag divergence up.
4. **A second change was prototyped and dropped:** an earlier drag rise for wedge sections. The training data like it; the holdout does not.
5. Not decided by this data: fin–body interference and aspect ratio (the new data are two-dimensional). The existing fin-on less fin-off pairs do not ask for an interference term (section 4).

## 2. Data found

| source | what it is | used |
|---|---|---|
| [NACA TN 1211](https://ntrs.nasa.gov/citations/19930081941) (Lindsey, Daley & Humphreys 1947) | section drag at zero lift by wake survey, seven 6 % sections of 4 in chord, two-dimensional, Mach 0.30–0.87, chord Reynolds number 0.7e6–1.5e6, natural transition: NACA 0006-63, 66-006, three circular-arc sections, two double wedges | **added to the registry, training**: `supersonic-sections-subsonic-tn1211`, 76 scored rows + 2 reference |
| [NACA RM A54A04](https://ntrs.nasa.gov/citations/19930088084) (Heitmeyer), already `unswept-wing-nose-shape-rm-a54a04` (training, reference rows) | 3 % wing on a body, sharp and round nose, Mach 0.61–0.93 and 1.2–1.9 | second witness for the airfoil's leading edge |
| [NACA TN 3501](https://ntrs.nasa.gov/citations/19930084143) (Nelson & McDevitt) | 22 isolated rectangular wings, aspect ratio 0.5–6, 2–10 % thick, Reynolds number 1.25e6–2.05e6, transonic bump | not registered: the report says "the drag data ... should be used with caution", the fence tare is 0.0014–0.0175 and its interference is unknown. Read as support only (section 3) |
| [NASA TN D-4013](https://ntrs.nasa.gov/citations/19670020050) (Arcas), re-read | model details | explains part of the Arcas increment (section 4) |
| [NASA TR R-100](https://ntrs.nasa.gov/citations/19630004995) (Stoney), re-read | fin pressure drag only (friction is calculated, not measured); interference "essentially zero" for configuration 109; warns of laminar fins at Reynolds numbers of 1e6–5e6 | text only |
| [NASA TN D-1958](https://ntrs.nasa.gov/citations/19630012011) (Blue Scout), already in the registry | body alone (A) and body with fins (D), transition fixed, Mach 0.6–1.03 | read as a sixth fin-on less fin-off pair |
| [NACA TN 3607](https://ntrs.nasa.gov/citations/19930084305) (Daley & Dick) | 64A004–012 sections, same tunnel and Reynolds numbers | not digitised: the drag axis is too coarse to read 0.001 |
| Pelletier & Mueller 2000; Mueller 1999 (flat plates at Reynolds numbers of 6e4–2e5) | low-Reynolds-number plates | **not obtained** (journal paywall; the DTIC copy `ADP010760` returned an error page). Nothing below a Reynolds number of 0.7e6 is in this work |

Reading of TN 1211: Fig. 6(a)–(g) rendered at 300 dpi, printed grid found by line detection and fitted (residual 0.0002 in `cd`), circles located by ring correlation and each checked by eye on a 0.001 overlay. Reading error 0.0003; registry uncertainty 0.0007 (0.0015 on the rise), own estimate, the report states none. The tunnel-wall correction (1–2.7 % of `cd`) was not applied by the report and is not applied here. Reynolds number per row is computed for an induction tunnel drawing room air `[INFERENCE: the report gives only the range, which it reproduces]`. Details and every reading: the folder's `source.md`.

## 3. Bowshock's model against the data

Mean `cd` at Mach 0.3–0.7 (chord Reynolds number 0.7e6–1.26e6). Model = `2 Cf (1 + 2 t/c)`, fully turbulent, 0.0094–0.0095 on average.

| section | measured | measured / model (after entry 29) | before |
|---|---|---|---|
| NACA 0006-63 (Bowshock's `airfoil`) | 0.0080 | 0.84 | 0.73 |
| NACA 66-006 | 0.0077 | 0.81 | 0.71 |
| circular arc, maximum at 30 % | 0.0089 | 0.94 | same |
| circular arc, maximum at 50 % (biconvex) | 0.0071 | 0.75 | same |
| circular arc, maximum at 70 % | 0.0091 | 0.96 | same |
| double wedge, ridge at 30 % | 0.0116 | 1.23 | same |
| double wedge, ridge at 70 % | 0.0104 | 1.10 | same |
| five sharp sections | | **1.00** | |

* **The form factor.** `1 + 2 t/c` adds 0.001 at 6 %. The seven sections of one thickness span 0.0067–0.0123, so section shape and transition are three times the factor. The data cannot test its slope with thickness (one thickness). TN 3501 at Mach 0.8, aspect ratio 2, read by eye off Fig. 15 (±0.001): 0.006 / 0.0085 / 0.0095 at 2 / 4 / 6 % against the model's 0.0076 / 0.0079 / 0.0082 `[INFERENCE: hand arithmetic at a Reynolds number of 1.8e6]`, i.e. 0.79 / 1.08 / 1.16; aspect ratio 1 reads 0.39–0.79. A steeper thickness slope than the model's and a part-laminar thin wing, inside that report's own caution. No change.
* **Laminar or turbulent.** At a Reynolds number of 1e6 with natural transition, smooth round-nosed and circular-arc sections are 4–25 % below the turbulent plate; a double wedge is 10–23 % above it (the report: separation at the 8.2° ridge). Fully turbulent is the right default for a painted fin and is the mean of the sharp sections; a polished airfoil fin is over-charged by up to a quarter.
* **Mach trend.** Round-nosed and circular-arc sections are flat to Mach 0.83–0.86, where the model's rise begins (`0.92 − t/c` = 0.86). The two double wedges rise from Mach 0.72–0.75 (0.0123 at 0.755, 0.0172 at 0.81, 0.034 at 0.855); the model does not.

## 4. Interference: the fin-on less fin-off pairs already in training

| pair | Mach | measured | Bowshock |
|---|---|---|---|
| Hart RM L52E06 (plate fins) | 0.7–0.9 | 0.102–0.135 | 0.133 |
| store RM SL56A30 (hexagonal) | 0.6–0.95 | 0.020–0.025 | 0.023–0.025 |
| RM L53J06 (four deltas, double wedge) | 0.5–0.8 | −0.006 to +0.014 | 0.021 |
| Blue Scout D − A (single wedge, blunt base; `use=reference` rows) | 0.6–0.75 | 0.126–0.132 | 0.142–0.143 |
| Arcas short | 0.6 / 0.8 / 0.9 | 0.078 / 0.099 / 0.156 | 0.058 / 0.056 / 0.055 |
| Arcas long | 0.6 / 0.8 / 0.9 | 0.097 / 0.118 / 0.181 | 0.058 / 0.056 / 0.055 |

Four pairs are at or below the model; only Arcas is above. TN D-4013 gives reasons outside the fin section: each fin carries a 0.1 in strip of No. 120 carborundum on a 2.8 in chord; the long model's fins-off body has its anchor slots faired flush while the short model's keeps the anchors (the two increments differ by 0.019); the fins sit on a boat-tail; and its rise from Mach 0.6 to 0.9 is the double wedge's early drag rise of section 3. A double wedge's +10–23 % would take the Mach 0.6 gap of the short model from −26 % to about −13 % `[INFERENCE]`. No interference term is supported.

## 5. The change (P1, adopted)

`crates/bowshock-sim/src/aero/fin.rs`: the nose-circle leading-edge term of the `Airfoil` section is multiplied by `transonic_ramp` of the Mach number normal to the leading edge (0 below `0.92 − t/c`, 1 from 1.05), the ramp its wave drag already has. Above the ramp nothing changes.

Evidence: the term added 0.0003 / 0.0026 / 0.0060 of `cd` at Mach 0.3 / 0.7 / 0.86 on the 6 % section. Measured on that very section (NACA 0006-63): 0.0080 / 0.0079 / 0.0091. The round-nosed 3 % wing of RM A54A04 is flat (0.125–0.131) from Mach 0.61 to 0.93 and below its sharp-nosed twin (0.150–0.174).

### Gates

Before = `94d5a0e` with the new folder in the registry (`scorecard`, `--calibrate`, `--level3`, `cargo test`).

| gate | before | after |
|---|---|---|
| new folder, two round-nosed sections (22 rows), rms z | 5.55 | **2.09** |
| new folder, five sharp sections (54 rows, untouched) | 4.61 | 4.61 |
| new folder, all 76 rows | 4.90 | 4.05 |
| RM A54A04 round nose, Mach 0.61-0.93 (6 reference rows), rms z / bias | 6.66 / +0.077 | 5.40 / +0.063 |
| Report 1238 elliptical series (33 reference rows) | 1.005 | 0.987 |
| training headline CD, 779 rows | 5.342 | **5.271** |
| training CD without the folder (703 rows; 5.387) | unchanged | unchanged (no row of it moves) |
| registry LOCO (`--calibrate`, training, physics-only CD0 rms of ln(data/model)), with the folder | 0.2141 | 0.2106 |
| the same without the folder, at `959d094` | 0.2015 | 0.2015 |
| fin-drag factor group in the LOCO selection | rejected (-212.2, -1.0 se) | rejected (-210.1, -1.0 se) |
| **holdout** headline CD (377 rows), every band | 6.143 | 6.143 (no holdout row moves) |
| training flights (21), mean abs apogee error / bias | 6.51 % / +4.15 | same (none moves) |
| **holdout** flights (35), mean abs error / bias | 11.50 % / +10.01 | 11.52 % / +10.03 |
| `--level3`, aero model form, inside 68 / 90 % (all 50; holdout 30) | 0.72 / 0.88; 0.60 / 0.80 | same |
| the app's band (delivered impulse -2.7 %), inside 68 / 90 % (all 50; holdout 30) | 0.76 / 0.92; 0.67 / 0.87 | same |
| `scorecard_regression` | | no headline beyond the slack of the old `baseline.json`; `baseline.json` then rewritten |

Flights that move: Hyperion-II +22.0 -> +22.3 %, Prometheus +4.2 -> +4.5 %, Altus ARCAS +18.8 -> +18.9 %. All holdout, the three rockets with airfoil fins, all further from the measurement. This is the same pattern as entries 21 and 27: a too-large drag term comes out, and flights that are already over-predicted go up. The seven `.ork` flights go from 13.9 % / +13.9 % to 14.0 % / +14.0 %; Bowshock above OpenRocket on identical inputs from +7.0 to +7.1 %, above RASAero II from +6.0 to +6.1 % (`docs/flight-comparison.md`).

## 6. The change that was dropped (P2)

Wedge sections (`DoubleWedge`, `Hexagonal`, `LeWedge`) starting their transonic rise at `0.78 − t/c` instead of `0.92 − t/c`, fitted to the two TN 1211 wedges. Scored at `959d094`:

| | P1 | P1 + P2 |
|---|---|---|
| new folder | 4.05 | 2.93 |
| training headline CD | 5.268 | 5.130 |
| Arcas short / long | 14.13 / 18.81 | 13.68 / 18.43 |
| `store-rm-sl56a30` (training; hexagonal, swept 48°) | 5.04 | 5.48 |
| **holdout** headline CD | 6.143 | **6.351** |
| holdout transonic band | 6.007 | 6.386 |
| `cone-finned-body-rm-l54a27` / `allen2005-tail-rocket` (holdout) | 7.19 / 4.51 | 7.67 / 4.79 |

Two-dimensional sections of one thickness do not carry to swept fins of low aspect ratio. Not adopted. The 22 wedge rows stay in the registry and show the gap (rms z 6.68).

## 7. Holdout disclosure

Every scorecard run prints the holdout. Five full scorecards were run in the prototype at `959d094` (without and with the folder, P1, P1 + P2, P1 again) and three on the tree of `94d5a0e` (with the folder, and P1 twice). So the holdout figures of one rejected variant (P2) were seen; it was rejected on them and on the training store. No parameter was fitted to holdout data. P2's constant (0.78) was set from the training folder before P2 was scored. P1 was adopted with the holdout flights known to move 0.3 point the wrong way.

## 8. What landed

* `crates/bowshock-sim/src/aero/fin.rs` (the ramp on the airfoil's leading-edge term) and its tests in `aero/tests.rs`.
* Registry folder `supersonic-sections-subsonic-tn1211` (training).
* Regenerated: `data/aero-calibration.json`, `baseline.json`, `level3.json`, `docs/validation.md`, the tables of `docs/accuracy.md`, `docs/flight-comparison.md`, `docs/openrocket-comparison*.md`, `docs/rasaero-comparison*.md`, `tools/flight-comparison/openrocket-on-rasaero.csv`.
* `bowshock-core/src/fins.rs` (the older facade) is not changed.

## 9. Still open

* Interference and aspect ratio at chord Reynolds numbers of 1e6–3e6: the measurement named in `ork-gap.md` §5.3 (a second small-fin body, fins on a cylinder) was not found. **Found afterwards:** AEDC-TR-75-125 Test 1 (twelve fin planforms on one body, fins on and off, Mach 0.80-1.30, chord Reynolds number 0.4e6-1.9e6); it decides the interference (none) in `docs/research/fin-interference.md`.
* Reynolds numbers below 0.7e6 (model-rocket fins): no data obtained.
* A double wedge's ridge: +10–23 % at 6 % and one ridge angle, and a drag rise from Mach 0.72. A hobby fin's 10–45° bevels are far outside it; no law was fitted.
* The leading edge of a `Rounded` slab below Mach 1: no data here; unchanged.

## 10. Reproduce

```sh
BOWSHOCK_RASP_ENG="$HOME/Documents/RASAero II/rasp.eng" cargo run --release -p bowshock-sim --example scorecard -- --no-docs --compare old.json   # the gates; also --calibrate, --level3
cargo run --release -p bowshock-sim --example scorecard -- --check-geometry crates/bowshock-sim/tests/data/validation/supersonic-sections-subsonic-tn1211
```

The fin-on less fin-off pairs of section 4 and the per-section ratios of section 3 are differences and ratios of the `points` of `target/scorecard.json` (configuration, vehicle, Mach, `data`, `model`). The reading of Fig. 6 is described in the folder's `source.md`; the page images and the scripts were not kept.
