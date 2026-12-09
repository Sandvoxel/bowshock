# Hexagonal fin sections: what `wedge_fraction` means, and what the flight fixtures should carry

Question (review item "hexagonal-fin fixtures over-charge thin-wedge wave drag by 13-28 %"): the flight fixtures carried `wedge_fraction = (FX1 + FX3) / 2 / root chord`; the model reads
`FinCrossSection::Hexagonal(f)` against the mean aerodynamic chord (`aero/fin.rs`: `tau = t / MAC`, wedge half-angle `atan(tau / (2 f))`; the `.CDX1` exporter, `bowshock-model/src/cdx1.rs`,
writes `FX1 = FX3 = f x MAC`). Which is the file's wedge?

## 1. What RASAero II's `FX1` and `FX3` are

RASAero II Users Manual v1.0.2.0 (C. E. Rogers and D. Cooper, 2019, <https://www.rasaero.com/dloads/RASAero%20II%20Users%20Manual.pdf>; read 2026-12-09):

* p. 14: "The leading edge diamond airfoil length and the trailing edge diamond airfoil length are measured **parallel to the body tube**" (Fig. 14a: "Diamond Airfoil Lengths Measured Parallel to Body Tube";
  the thickness "Measured at Half-Span").
* p. 16-17, Figs. 15-16: "When a leading edge and/or a trailing edge diamond airfoil length is required ... and the ... lengths vary along the fin span, the **average** leading edge diamond airfoil
  length and the average trailing edge diamond airfoil length are used"; the figure labels the two lengths "Measured at Half-Span", "Constant Along Fin Span" or "Vary Along Fin Span (enter the average)".
  The thickness is likewise averaged when it varies.

So the file holds **two lengths in inches, one pair for the whole fin, not fractions of any chord**; a fin whose bevels are really a constant fraction of the local chord is entered at its half-span value.
The manual gives no formula for its hexagonal-section drag (`[INFERENCE]`: it uses the lengths as stated and the wedge angle `atan(t / (2 l))` they imply; nothing in the manual says otherwise).
The sources the repository cites do not define a "hexagonal wedge fraction" either: Barrowman's thesis and Niskanen's *OpenRocket Technical Documentation* (`/tmp/aero-research/pdf` copies, grep: no
hexagonal section in either; Niskanen's example rocket has "double-wedge" fins); Hoerner (*Fluid-Dynamic Drag*, ch. XVII eqs. 31-34, `docs/aero-references.md`) gives the
two-dimensional `K = (c/x)/(1 - x/c)` for a double wedge with the maximum thickness at `x`, in fractions of the section's own chord, which is the same statement as the repository's `2 tau^2/(f beta)`
(slope `1/f` over a length `f c` at each end). Chord fractions are the natural variable of a two-dimensional section; for a tapered fin with constant-length bevels (a machined bevel has a constant width,
`[INFERENCE]` about the builders' hardware) the physical variable is the length.

## 2. What the model's `Hexagonal(f)` is

`FinCalc::drag` evaluates one wave-drag number per fin set: `cd_w = tau (Cp_leading(theta) + |Cp_trailing(theta)|)` on the planform, `tau = t / MAC`, `theta = atan(t / (2 f MAC))`. The wedge it sees is of length
`f x MAC` at every spanwise station, i.e. a constant length: the same thing the file stores. **The model's semantics (a fraction of the mean chord, equivalently a fixed length `f MAC`) are the right ones for
RASAero II's `FX1`/`FX3`; the fixture value was wrong**: it divided by the root chord, so the model saw a wedge `MAC / c_r` = 0.67-0.73 of the file's, a steeper angle and more wave drag.

(The 3D engine reads the same number as a fraction of the *local* chord, `grid3.rs` `xi / wedge_fraction`; for it a tapered fin cannot carry a constant length in one number. The fixtures' stored
`tables/*.3d.json` of `dont-debate-this` and `ion-drive` were solved with the old values.)

## 3. Numerical check

For each hexagonal fixture, the wave drag on the planform of the file's fin with the file's lengths, integrated over the span (constant lengths `FX1`, `FX3` and constant thickness `t`, as the manual's
Fig. 15 has them; 4000 strips; exact pressures `wedge_compression_cp(theta_le)`, `wedge_expansion_cp(theta_te)` of `bowshock_reference::fin_wave`, at their Mach 1.15 floor below it):

`cd_file = (1/S) integral t (Cp_c(atan(t/(2 FX1))) - Cp_e(atan(t/(2 FX3)))) dy = t (Cp_c - Cp_e) / ((c_r + c_t)/2)`

against the model's single evaluation `tau (Cp_c(theta) - Cp_e(theta))` with `tau = t / MAC` and `theta = atan(tau / (2 f))`, for the old `f` (root chord, arithmetic mean; limited to 0.01-0.5 as the model and
both harnesses do) and the new one (harmonic mean over MAC). The last column is the ratio the model gives after the change: what is left is `(c_r + c_t) / (2 MAC)`, see section 5.

Model / file's fin, `cd_w` on the planform at Mach 1.2, 1.5, 2, 3 (the plateau is held at its Mach 1.15 value below; the transonic ramp and sweep are common to both and not in the ratio):

| fixture (wedge angles LE / TE) | `f` before | after | before: 1.2 / 1.5 / 2 / 3 | after: 1.2 / 1.5 / 2 / 3 | `(c_r + c_t)/(2 MAC)` |
|---|---|---|---|---|---|
| Kinsel A-601 (45 / 45 deg) | 0.00735 -> 0.01 | 0.0101 | 0.93 / 0.93 / 0.93 / 0.93 | 0.93 / 0.93 / 0.93 / 0.93 | 0.929 |
| Kline-Rogers L500 (5.4 / 11.8) | 0.0436 | 0.05625 | 0.80 / 1.21 / 1.13 / 1.20 | 0.70 / 0.88 / 0.87 / 0.92 | 0.750 |
| Proteus 6 (2.7 / 5.4) | 0.1485 | 0.18506 | 1.32 / 1.21 / 1.21 / 1.24 | 1.21 / 0.97 / 0.97 / 0.99 | 0.913 |
| Qu8k (9.5 / 11.8) | 0.0307 | 0.04362 | 1.04 / 1.35 / 1.35 / 1.39 | 0.86 / 0.95 / 0.93 / 0.95 | 0.883 |
| FMJ (14.0 / 26.6) | 0.015 | 0.01856 | 1.00 / 1.00 / 1.68 / 1.71 | 0.90 / 0.92 / 1.27 / 1.33 | 0.919 |
| Don't Debate This (5.4 / 5.4) | 0.0833 | 0.12141 | 1.03 / 1.29 / 1.27 / 1.27 | 0.87 / 0.87 / 0.87 / 0.87 | 0.865 |
| Ion Drive (3.6 / 5.3) | 0.0658 | 0.0912 | 1.15 / 1.28 / 1.27 / 1.30 | 1.00 / 0.92 / 0.91 / 0.93 | 0.879 |
| Caliber Isp (8.1 / 14.0) | 0.0404 | 0.05575 | 0.91 / 1.31 / 1.31 / 1.38 | 0.77 / 0.98 / 0.93 / 0.97 | 0.810 |
| Wildhorn (9.1 / 9.1) | 0.0833 | 0.1221 | 1.04 / 1.40 / 1.27 / 1.29 | 0.86 / 0.86 / 0.86 / 0.86 | 0.855 |

(The Mach 1.2 and FMJ numbers are not smooth because the leading wedge of 14 degrees, and the trailing expansion of 27, are near the detachment of the exact pressures; the repository's interpolation there is
its own, `docs/aero-changelog.md` entry 12.) Model drag **before / after** the change, same Mach numbers: Kinsel 1.00 (the old 0.00735 was held at the bound 0.01, which by coincidence is 45.3 degrees;
the new 0.0101 is 45.0), Kline-Rogers 0.88 / 0.73 / 0.77 / 0.76, Proteus 0.91 / 0.80 / 0.80 / 0.80, Qu8k 0.83 / 0.71 / 0.69 / 0.68, FMJ 0.90 / 0.92 / 0.76 / 0.78, Don't Debate This 0.84 / 0.67 / 0.68 / 0.68,
Ion Drive 0.87 / 0.71 / 0.72 / 0.72, Caliber Isp 0.85 / 0.75 / 0.71 / 0.71, Wildhorn 0.82 / 0.61 / 0.67 / 0.67.

Two corrections show up besides the root-chord error:

* **Unequal bevels.** The thin-wedge wave drag is proportional to `1/FX1 + 1/FX3` (the compression on the leading wedge plus the expansion on the trailing one, `2 theta/beta` each). One number for both
  edges must therefore be the *harmonic* mean `2 FX1 FX3 / (FX1 + FX3)`; the arithmetic mean under-charges by 14 % (Kline-Rogers), 11 % (Proteus 6, FMJ), 7 % (Caliber Isp), 4 % (Ion Drive), 1 % (Qu8k).
  The fixtures now carry the harmonic mean over MAC. (Column "arith" of the scratch run: Kline-Rogers 0.65-0.78 of the file's wave drag against 0.70-0.92 with the harmonic mean.)
* **The span-integral normalisation** (section 5).

## 4. Effect on the flights (scorecard headline run: default finish, thrust with altitude, nozzles as in the fixtures; `flight_comparison -- rasaero`, geometric apogee above the pad)

| flight | peak Mach | measured | apogee before | after | error before | after |
|---|---|---|---|---|---|---|
| Kinsel A-601 | 2.08 | 42 771 | 45 879 | 45 907 (+0.1 %) | +7.3 % | +7.3 % |
| Kline-Rogers L500 | 1.79 | 24 771 | 21 540 | 22 223 (+3.2 %) | -13.0 % | -10.3 % |
| Proteus 6 | 2.95 | 85 067 | 105 607 | 106 716 (+1.1 %) | +24.1 % | +25.4 % |
| Qu8k | 3.58 | 121 478 | 150 728 | 157 879 (+4.7 %) | +24.1 % | +30.0 % |
| FMJ balls 005 | 2.28 | 37 981 | 36 241 | 36 790 (+1.5 %) | -4.6 % | -3.1 % |
| FMJ black rock 6 | 2.44 | 30 038 | 30 412 | 30 776 (+1.2 %) | +1.2 % | +2.5 % |
| Don't Debate This | 3.12 | 56 573 (barometric, as read) | 63 105 (58 753 as read) | 65 120 (60 611 as read, +3.2 % geometric) | +3.9 % | +7.1 % |
| Ion Drive, the five Caliber Isp, every other fixture | <= 0.88 | | unchanged | unchanged | | |

Subsonic fixtures do not move at all (measured: the Ion Drive and Caliber Isp apogees are identical before and after to the foot): the wave drag is ramped on in the Mach number normal to the mid-chord sweep
line, starting at `clamp(0.92 - tau, 0.80, 0.95)` (`transonic_ramp`), which Ion Drive (peak Mach 0.80) and the Caliber Isp flights (0.65-0.88) do not reach; the HMC and the other rounded/square fixtures
carry no wedge. Correcting the convention makes the fins' wave drag smaller on every supersonic hexagonal flight and so raises every
apogee; it **improves the flights that were low (Kline-Rogers, FMJ balls) and worsens the ones that were already high (Qu8k, Proteus 6, Don't Debate This)**. The convention is the file's, so this is what
the model's drag is, not a tuning choice: the gap that is left on the two highest flights is not a fin wave-drag convention error (`/tmp/supersonic-diag.md`: thrust with altitude, base drag,
atmosphere, skin finish).

## 5. What is not changed

* The model's `tau = t / MAC` for the wave drag on the planform. For a constant-thickness fin the span integral of the wave drag over the planform is `t Cp / (S/b)` with `S/b = (c_r + c_t)/2`, not
  `t Cp / MAC`; with the same wedge length the model is low by `(c_r + c_t)/(2 MAC)` = 0.75-0.93 on these fins (last column of the table above; the entry is exact for a constant-length bevel, to the thin
  or the exact pressures alike). Using the planform's mean chord for the wave drag of a section of constant thickness would raise it by 7-33 %; it is a change in `bowshock-sim/src/aero/fin.rs` that also moves
  registry configurations with tapered wedge fins (training split), so it is not made here.
* The registry (`crates/bowshock-sim/tests/data/validation`) writes `hexagonal_fraction = (A + B)/2/CR` for the AEDC-TR-75-125 GRM fins (0.361, 0.286, 0.183; F34 and F35 are tapered, MAC 4.34 and 5.85 in,
  constant-length bevels 1.6 in, so the fractions of MAC are 0.37 and 0.27, and the registry's thin-wedge wave drag on those two fins is 29 % and 50 % above the file's, the ratio of the fractions); the Aerobee fin there is
  written over the mean chord (33.5 in against a MAC of 33.8). `bowshock-core/tests/fin_gates/rockets.rs` (line 172) also divides by the root chord (that fin was not checked). Not edited: training data.
* `FinSection::MIN_WEDGE_FRACTION = 0.01` (model and both harnesses' `clamp(0.01, 0.5)`): the exact pressures are bounded, so the reason for the bound (Ackeret's `1/f` growth) is gone; the old Kinsel value
  (0.00735) was silently raised to it. The corrected Kinsel value is 0.0101, just above the bound; a fin with a bevel shorter than 0.8 % of its MAC (0.1 in on Kinsel's) would still be limited.
* `wildhorn-euroc22`: its `.CDX1` is not in the repository or on disk; `FX = 0.9843` in is taken from the old value (0.083338 x 11.811 in, which is the team's 25 mm to the transcription's rounding).

## 6. Reproduction

The check is a stand-alone cargo project that depends on `bowshock-reference` by path (about 80 lines: the `truth` function integrates `t (wedge_compression_cp(m, atan(t/(2 l1))) - wedge_expansion_cp(m, atan(t/(2 l3)))) / c_avg`
over 4000 strips and the `model` function is `exact_wedge_wave_drag(theta, theta, t/MAC, m)` with `theta = atan(t/(2 f MAC))`, `f` limited to 0.01-0.5; the fin dimensions are those of the `.CDX1` examples of the RASAero II
download: `Kinsel_P4935_A-601_Rocket`, `L500Roc`, `Proteus6`, `Qu8k`, `Full Metal Jacket1/2`, `DontDebateThisN5800MinDia`, `IonDrive`, `CalIsp1-5`). The apogees are `cargo run --release -p bowshock-sim --example flight_comparison -- rasaero`
with `BOWSHOCK_RASP_ENG` set, before and after the edit of the 14 fixture files.
