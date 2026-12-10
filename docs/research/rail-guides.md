# Launch lugs, rail buttons and rail guides: what was measured, and what it decides

Research note of `docs/aero-changelog.md` entry 28, 10 Dec 2026. Before = `959d094`. The button term of section 5 was prototyped in a detached worktree and **adopted**; the launch lug is unchanged.

## 1. Answer

| | verdict | on what |
|---|---|---|
| **Rail buttons and guides** | **Bowshock's level is right; RASAero II's is two to three times too high (twice the infinite cylinder in the free stream, three times a guide that stands in the layer).** Decided by measurement. | Gaudet & Winter, RAE TM Aero 1538 (1973): circular cylinders standing on a balance in a tunnel wall under a turbulent boundary layer, 0.1 to 2 layer thicknesses long, Mach 0.2 to 2.8. Infinite cylinder 1.2-1.5 on the frontal area; as tall as the layer 0.8-1.1; inside it 0.1-0.9. RASAero II: 2.8 from Mach 2, 3.1-3.8 at Mach 1.2-1.5. |
| Bowshock's button term in detail | 2-12 % high for a button as tall as the layer or taller, 6-40 % high at 0.4-0.6 of the layer, 45-110 % high at 0.2 of it. Replaced by the report's own correlation (section 5; adopted). | the same data through the registry: rms z 5.85 -> 0.88 on 50 rows |
| **Launch lug** | **Not decided.** Bowshock's lug (0.2-0.7 frontal discs) agrees with the published theory and with the nearest measured shape; the only measurement of a lug reads 3 discs and cannot be trusted to a factor of two; RASAero II's 5.7 discs is above all of them. Not changed. | DeMar 1995 (teaching tunnel, 3 g on a 1 g balance); Estes TR-11 is theory, not a tunnel test; Wieghardt's prism in Hoerner |

Gates of the change (section 5): nothing fails, nothing but the term itself improves. Every whole-rocket number moves by a hair in the direction of less drag (flights +0.003 to +0.06 point of mean error, registry training CD 5.383 -> 5.387, LOCO 0.2015 -> 0.2026), because the model's flights are already high and its only two registry configurations with a button are already under-predicted.

## 2. What was found (every source of the assignment, and what it actually holds)

| source | what it holds | use |
|---|---|---|
| **Gaudet & Winter, "Measurements of the Drag of Some Characteristic Aircraft Excrescences Immersed in Turbulent Boundary Layers", RAE TM Aero 1538, 1973** (amended paper 4 of AGARD CP-124). DTIC AD0918999, https://archive.org/details/DTIC_AD0918999 | Section 4.4: cylinders d = 12.7 mm, s/d = 1, 1.5, 2, 4, 6, 10, 20, on a strain-gauge balance plate flush in the wall of the RAE 8 ft x 8 ft tunnel; Mach 0.2, 0.8, 1.4, 2.2, 2.8; `Re_d` 1.3e4-1.6e5; wall layer turbulent, zero pressure gradient, 80-200 mm, `cf` 0.0012-0.0022 measured on the same balance. Fig. 18 prints the Mach 1.4 points; figs. 19-22 the correlations (infinite cylinder, cylinder as long as the layer, drag-defect function). Plots only. | **the deciding dataset**; registry, training |
| Young & Paterson, *Aircraft Excrescence Drag*, AGARDograph 264 (1981), section 4.2.3. DTIC ADA106030, https://archive.org/details/DTIC_ADA106030 | Reproduces the RAE figures (4.12-4.15) and adds Pallister's transonic points (ARA Report 37, 1974): the cylinder as long as the layer is 0.54-0.78 of the infinite one between Mach 0.6 and 1.4. The repository already cited this book for "0.45-0.47" (`base-drag.md` section 5) without the cylinder data behind it. | cross-check; Pallister's report itself was not found (NTIS N76-18068, no scan) |
| Hoerner, *Fluid-Dynamic Drag* (1965), ch. V section 2 (pp. 5-6 to 5-8), ch. III; OCR text https://archive.org/details/FluidDynamicDragHoerner1965 | Wieghardt's low-speed floating-element measurements: drag of a protuberance inside a turbulent layer on the mean dynamic pressure over its height, `q_eff = 0.75 q (h/delta)^(1/3)` (eq. 9-10); "independent" coefficients on that pressure: plates 1.0-1.3, prismatic bodies lying along the wall "down to a constant level ... 0.74" for a length over the height, a circular pin 0.80 (fig. 13; the pin's number as quoted by Niskanen 2009 section 3.4.6, the figure's numerals are not in the OCR). Incompressible, `R_x` 7e6, layer 67 mm. | cross-check of the low-speed button (0.35 at a fifth of the layer against the RAE 0.35); the nearest measured shape to a lug (a solid prism) |
| **Gregorek, Estes TR-11 (1970)**, pp. 25-26 (scan OCR'd: https://openrocket.info/assets/estes_drag.pdf) | **No lug measurement.** "We'll have to do this all with theory, since not too many aerodynamic tests have been conducted on soda straws and similar tubes." Bounds: a solid disc (1.2 on the disc) and a ring (1.2 on the ring), plus `0.0045` on the inside and outside surfaces (eq. 24). The assignment's "launch lug drag from wind-tunnel tests" does not exist in it. | the published theory: 0.47-0.66 discs for its 0.15/0.17 in lug, 1-2 in long |
| **DeMar, "Model Rocket Drag Analysis using a Computerized Wind Tunnel", NAR R&D, NARAM-37 (1995)**, https://www.rocketmime.com/rockets/ModelRocketDragAnalysis.pdf | The one measurement of a lug: BT-20 model, with and without a 1/8 in x 2 in lug, 80/100/120 km/h: 3.3/7.7/10 g against 6.3/9.7/13 g ("added 29 % to the Cd"); two wire loops 5.3/9.3/11.7 g. | registry, **reference only** (section 4.2) |
| Van Milligan, "Drag of Launch Lugs, Rail Buttons, and Launch Guides", NARCON 2017, https://www.apogeerockets.com/downloads/PDFs/launch-lug-drag.pdf; *Peak of Flight* 647 | CFD (Autodesk Flow Design at 10x scale; "the one question that I cannot answer is: how accurate is the Flow Design software?"). No tunnel or flight. | none (not measured) |
| Van Milligan, "Development of the Fly-Away Rail Guides" (NARAM-52, 2010); Air Command Rockets day 213 (drop-away buttons) | hardware development and flights; no A/B apogee or drag with and without buttons was found in either | none |
| NASA TN D-7369 (Stallings, Lamb & Howell), NACA TN 2960 (Gowen & Perkins) | already in the repository: cylinders in a *laminar* layer at Mach 2.3-4.6; infinite cylinders. Gowen & Perkins' points are on the RAE report's fig. 20 and agree with its curve. | superseded for this purpose by the turbulent-layer data |
| Niskanen, OpenRocket technical documentation (2009/2013), section 3.4.6 (the published text only; no code was read) | lug: `max(1.3 - 0.3 l/d, 1)` times the stagnation coefficient on a reference area that includes the bore once `l > d`; pins as lugs of the same frontal area. Cites Hoerner's 0.74 and 0.80. | context |

Not found after searching: a wind-tunnel or flight A/B test of a hobby rocket with and without rail buttons; any measurement of a lug or an open streamwise tube on a wall at a flight Reynolds number; an ESDU item reachable without a subscription (ESDU's excrescence items rest on the same RAE/ARA tests per AGARDograph 264); Mandell, Caporaso & Bengen (1973), whose own verdict Van Milligan quotes: "the prediction of drag due to launch lugs remains ... almost a matter of empirical art".

## 3. The data that went into the registry

Both folders are **training, by decision** (added to decide this term; the button term was then rebuilt from the first), split fixed in `geometry.toml` and `source.md` before the model was run on them through the registry. Before that the old term had been worked by hand against six of the fig. 18 points.

### 3.1 `gaudet-winter-rae-tm1538-cylinders` (50 rows, scored)

* New data quantity **`CD_prot`**: drag of the vehicle's protuberances on their own frontal area (height x diameter of a button; the disc of a lug's outer diameter) at the free stream's dynamic pressure. Model: `DragBreakdown::protuberances x A_ref / frontal area`. A component quantity, like `CD_nose`; its own headline; not in the calibration (`calibrate.rs` takes `CD0`, `CA_nobase`, `CNa`, `Xcp_cal` only).
* **34 rows are the measured points of fig. 18** (Mach 1.4; s/d 1 to 20; `Re_d` 2e4 to 1.65e5), read at 300 dpi to 0.01. u = 0.04.
* **16 rows are derived from the report's correlations of its own measurements** at Mach 0.2, 0.8, 2.2, 2.8 (tagged `derived`): as long as the layer = fig. 21 ratio x fig. 19 infinite cylinder (u 0.05); 0.2, 0.4, 0.6 of the layer = that less fig. 22's defect function x fig. 2's `cf` (u 0.06 at Mach 0.2; **u 0.10 at Mach 0.8, 2.2, 2.8, because the four compressible curves of fig. 22 cross and their labels point into the bundle**: which curve is which is uncertain by about 35 in `F`).
* **The vehicle is a device, not a rocket**: a long 0.5 m body with one button of the cylinder's size at the station where the model's own layer (`0.37 x/Re_x^0.2`) is as thick as the tunnel wall's at the row's Reynolds number (9-18 m from the tip). The model is shown the measured h/delta, `Re_d` and Mach number; its local `cf` there is within 5 % of the wall's measured one.
* **Judgement call that matters `[INFERENCE]`**: the report does not say on which wall the cylinders stood; the roof's layer is 25-30 % thicker than the side wall's. The registry takes the roof's (143 mm at Mach 1.4), because then the 10-diameter cylinder is as long as the layer and has the report's own value for that case (0.77 of the infinite cylinder), and the report says the layer was "of the order of 10d". With the side wall's layer every "inside the layer" row would sit 25-30 % deeper than stated.

Measured values (on the frontal area, free-stream dynamic pressure):

| | Mach 0.2 | 0.8 | 1.4 | 2.2 | 2.8 |
|---|---|---|---|---|---|
| infinite cylinder, `Re_d` 4.2e4 | 1.22 | 1.32 | 1.45 | 1.30 | 1.23 |
| as long as the layer is thick | 0.79 | 1.01 | 1.09 (1.07-1.17) | 0.94 | 0.83 |
| 0.6 of the layer | 0.65 | 0.72 | 0.90 (0.88-0.95) | 0.78 | 0.67 |
| 0.4 | 0.55 | 0.56 | 0.74 (0.71-0.81) | 0.65 | 0.51 |
| 0.2 | 0.35 | 0.32 | 0.44 (0.39-0.57) | 0.44 | 0.32 |
| 0.1 | | | 0.23 (0.09-0.41) | | |
| 2 layers long | | | 1.28 (1.25-1.33) | | |

(Mach 1.4: measured points, the range is over `Re_d` 2e4-1.65e5, rising with it. Other columns: derived as above.) Through Mach 1 the infinite cylinder peaks at 1.69 + 0.08 log10 `Re_d` at Mach 0.94 (Welsh's flight test in fig. 20), about 2.1.

### 3.2 `demar-naram37-launch-lug` (3 rows, reference only)

Lug increment 3.0 / 2.0 / 3.0 g at 80 / 100 / 120 km/h = **6.9 / 2.9 / 3.1 frontal discs** (0.17 in outer diameter assumed, air at 25 C), +-0.6 g = 0.6-1.4 discs. Reference only because: readings are thirds of a gram on a balance of 0.5-1 g resolution; the model's own coefficient read 0.50 / 0.75 / 0.68 at the three speeds; the same 3 g at 44 % of the dynamic pressure is not a lug's drag but the lug changing the flow on a body at a length Reynolds number of 4-5e5 (the unpainted model read 13-80 % more than the painted one); reference area, fin count and lug diameters are not given. Kept as the only one, as an upper bound.

## 4. Bowshock's model against the data, term by term

### 4.1 Rail button (`aero/drag.rs::button_drag`)

Old term: Gowen & Perkins' infinite-cylinder curve x 0.85 (finite length, own estimate) at the mean dynamic pressure and the mean Mach number of a 1/7-power velocity profile over the button's height.

| what the term has to get right | old term | measured (RAE) | reading |
|---|---|---|---|
| **level, button as tall as the layer** | 0.81 / 1.06 / 1.21-1.23 / 0.96 / 0.91 at Mach 0.2 / 0.8 / 1.4 / 2.2 / 2.8 | 0.79 / 1.01 / 1.07-1.17 / 0.94 / 0.83 | +2 to +12 %: right |
| **taller than the layer** (2 layers, Mach 1.4) | 1.33-1.35 | 1.25-1.33 | +1 to +7 %: right |
| **height/delta effect inside the layer** (the frontal pressure drag in the body's boundary layer) | `(h/delta)^(2/7)`: 0.86 / 0.77 / 0.63 of the full-layer value at 0.6 / 0.4 / 0.2 | 0.82 / 0.67 / 0.40 (Mach 1.4), 0.83 / 0.69 / 0.45 (Mach 0.2) | **too flat**: +6 to +23 % at 0.6 of the layer, +13 to +41 % at 0.4, +44 to +110 % at 0.2 (over the five Mach numbers); at 0.1 the old term gives 0.63-0.66 against 0.09-0.41. The cylinder loses more than the layer's dynamic-pressure deficit (a separation ahead of it; Hoerner's `(h/delta)^(1/3)` has the same fault). |
| **friction dependence** | none | the defect scales with the local `cf`: at a given h/delta the drag rises as the Reynolds number rises (fig. 18: 0.39 -> 0.57 at 0.2 of the layer over a decade) | missing |
| **Mach number** | the peak of the cylinder curve at the *layer's* mean Mach number: Mach 1.2-1.3 in the free stream for a button half the layer tall | the report evaluates the infinite cylinder at the free stream's Mach number; peak at 0.94 (Welsh), 1.45 at Mach 1.4 | the old table is 17 % high at Mach 1.4 (1.70 against 1.45: a straight line from 2.1 at Mach 1 to 1.5 at Mach 1.6) and a third high at Mach 0.8 (1.77 against 1.32); the lower mean Mach number hid most of it |
| **RASAero II** (from its outputs, `supersonic-gap.md` section 3) | | 2.8 on `h d` from Mach 2, 3.1 at Mach 1.5, 3.8 at Mach 1.2 = **2.0-2.3 times the infinite cylinder in the free stream**, 3-9 times a cylinder inside the layer | not supported by any measurement |

All 50 rows through the registry: rms z **5.85** (old) -> **0.88** (prototype).

A real button at sea-level Reynolds numbers stands at 0.4-1.2 of the layer, where the old term is within about 20 % (Python transcription of both, on `h d`):

| button, station | Mach 0.3 | 0.6 | 0.9 | 1.2 | 1.5 | 2.0 | 2.8 | h/delta |
|---|---|---|---|---|---|---|---|---|
| 1010 (8 x 11 mm), 0.6 m: old / new | 0.76 / 0.73 | 0.90 / 0.94 | 1.14 / 1.36 | 1.35 / 1.34 | 1.18 / 1.16 | 1.00 / 1.06 | 0.95 / 0.98 | 0.76-1.19 |
| 1010, 1.5 m | 0.61 / 0.48 | 0.71 / 0.60 | 0.85 / 1.00 | 1.09 / 1.00 | 1.03 / 0.85 | 0.83 / 0.79 | 0.79 / 0.74 | 0.37-0.57 |
| 1515 (12.7 x 16 mm), 2.5 m | 0.62 / 0.51 | 0.72 / 0.65 | 0.87 / 1.06 | 1.11 / 1.06 | 1.04 / 0.90 | 0.84 / 0.83 | 0.80 / 0.78 | 0.39-0.60 |
| Proteus 6's guide (17.8 x 38 mm), 3.7 m | 0.62 / 0.52 | 0.72 / 0.70 | 0.88 / 1.11 | 1.12 / 1.10 | 1.05 / 0.94 | 0.85 / 0.86 | 0.81 / 0.79 | 0.39-0.62 |
| RASAero II | | | | 3.8 | 3.1 | 2.8 | 2.8 | |

Consequences for the two open items:
* **Proteus 6** (`supersonic-gap.md` section 4.3-4.4): its coast excess needs 2.4-3.4 on the guides' frontal area. The infinite cylinder is 1.2-1.4 at Mach 1.5-2.8; a guide at 0.4-0.6 of the layer 0.8-0.9. **The excess is not the guides**, unless they were something far bluffer than the file's 1.5 x 0.7 in. It is unexplained (mass, finish, another protuberance).
* **The three `.ork` flights whose rail guides are drawn as a 10 or 16 mm lug** (`ork-gap.md` section 4.3): the buttons the lug stands for are 0.5-1.0 on `h d` each, i.e. 0.9-1.4 cm^2 for two 1010 buttons and 2-3 cm^2 for two 1515 `[INFERENCE: arithmetic]`, against 0.27-0.7 cm^2 for the drawn lug in Bowshock and 4.5-11.5 cm^2 in RASAero II. The earlier estimate "0.005-0.02 of Cd more than Bowshock's lug" stands (now 0.004-0.013); RASAero II's charge is four to five times the hardware.

### 4.2 Launch lug (`aero/drag.rs::lug_drag`), not changed

Bowshock: Darcy-Weisbach pressure drop of the bore at the free stream's speed (`f L/d` on the bore area, Swamee-Jain) + `0.7 (stagnation + base)` on the ring. Units below: frontal discs of the outer diameter.

| term | Bowshock | published / measured | reading |
|---|---|---|---|
| **friction on the lug's surfaces**: inside | the Darcy term: 0.53 (0.15/0.17 in x 2 in lug at 33 m/s), 0.26 (1 in), 0.35 (1/4 in x 75 mm at 100 m/s), 0.06 (a 10 mm x 20 mm ring) | TR-11 (theory): 0.0045 on the inner surface = 0.19 / 0.09; a bore cannot lose more than the pressure across it, `(stagnation + base)` on the bore = 0.76 | Bowshock's is 2.8 times TR-11's flat-plate friction (pipe friction at the free stream's speed and a 60 um bore, own estimate) and below the bound for `f L/d < 1.1`, i.e. lugs shorter than about 20 diameters at these Reynolds numbers. **Not capped above that** (a lug of 40 diameters would be charged twice the bound): a physical inconsistency, noted, not changed (no data). |
| outside | **none** | TR-11: 0.0045 on the outer surface = 0.21 / 0.11 / 0.18 / 0.04 for the four lugs | **missing** in Bowshock; it roughly cancels the excess of the inside term against TR-11 |
| **frontal pressure drag in the body's boundary layer** | `0.7 (0.85 + 0.12)` on the ring at the *free stream's* dynamic pressure: 0.15 / 0.15 / 0.14 / 0.13; no height/delta effect | TR-11: 1.2 on the ring = 0.27; Hoerner/Wieghardt: a protuberance of height h sees `0.75 (h/delta)^(1/3)` of the dynamic pressure (0.5-0.75 for a lug of 0.3-1 layer) | the factor 0.7 (own estimate) is close to what the layer does to a lug about half the layer tall; no h/delta dependence. On a small rocket (lug as tall as the layer or taller) it under-charges by up to 25 %, on a large one it is about right. |
| **interior flow of an open lug** | the bore carries the free stream's speed whatever its length | not measured anywhere found. Limits: a short ring passes the flow (TR-11's ring, 0.27); a long lug is a solid body: Wieghardt's prism lying along a wall, **0.74 at the layer's mean dynamic pressure, at most 0.56 at the free stream's** (Hoerner p. 5-8); a blunt cylinder in the free stream 0.8-1.0 (Hoerner ch. III) | Bowshock's totals, 0.68 / 0.41 / 0.49 / 0.19, lie between the ring and the solid limits and within 20 % of TR-11's 0.66 / 0.47 / 0.59 (0.30 for the ring, where TR-11's 1.2 is the larger) |
| **total against the one measurement** | 0.68-0.70 (the registry's three rows) | DeMar: 2.9-3.1 (+-0.6-0.9) at 100-120 km/h, 6.9 at 80 km/h | DeMar is 4.4 times Bowshock, and 2-3 times a solid blunt cylinder at the full dynamic pressure: more than the lug itself can have; the rest is the lug's effect on a laminar/transitional model (a turbulent wedge behind it is worth about 0.8 disc `[INFERENCE]`, which a flight at 10-100 times the Reynolds number does not have) |
| **RASAero II** | | 5.7 discs for a drawn lug (2.9 each if it counts two) | 1.9 times DeMar's number, 8-10 times the solid-body measurements. If it is two lugs at 2.9, it is DeMar's number per lug; whether that is where it comes from is not known. |

**Reading.** Nothing measured says Bowshock's lug is wrong, and nothing measured confirms it to better than a factor of about two. The published theory (TR-11) and the nearest measured shape (a prism lying on a wall) put a lug at 0.3-0.75 discs; Bowshock is 0.2-0.7. RASAero II's 5.7 is above every number, including the one coarse measurement that is on its side. Three known weaknesses of Bowshock's formula, none of them decidable with the data found and each worth at most a few tenths of a disc: no friction on the outside, no cap on the bore loss for very long lugs, the frontal ring at the free stream's pressure times an estimated 0.7. **Left as it is.**

## 5. The change and its gates

**Change**: `button_drag` becomes the report's method (eqs. 6-7, figs. 20-22) on the model's own boundary layer:

* infinite cylinder `g(M) + 0.08 log10 Re_d` from Mach 0.6 (fig. 20, with Welsh's transonic peak), 1.2 at low speed;
* a button as tall as the layer: 0.65 / 0.69 / 0.77 / 0.79 / 0.77 / 0.72 / 0.675 of it at Mach 0.2 / 0.5 / 0.8 / 1.05 / 1.4 / 2.2 / 2.8 (fig. 21);
* inside the layer: less by `F(M, h/delta) cf` (fig. 22: one curve at Mach 0.2, the mean of the four compressible ones from Mach 0.8, linear between);
* above the layer: the infinite cylinder on the part outside (eq. 7);
* layer: `delta = 0.37 x/Re_x^0.2` as before; `cf = (2 log10 Re_x - 0.65)^-2.3` (Schlichting) x the model's turbulent compressibility factor.

Own choices, each stated in the doc comment: `cf` held at 0.0022, the top of the tested range (a rocket's is 0.002-0.0035; Wieghardt's protuberances at `cf` 0.0027 are 9 % above the held value at half the layer and 23 % above the unheld one, so holding is the better and the higher-drag choice); the fig. 21 ratio held beyond Mach 2.8; the low-speed cylinder is the subcritical 1.2 (the report's falls to 0.97 at `Re_d` 1.6e5 at Mach 0.2); one mean curve for the four compressible defect curves (within 15 % of each other, in no order of Mach number). No constant was fitted to anything: every number is a figure reading.

**Gates** (before = `959d094` with the two folders in the registry; after = the change; `scorecard`, `--calibrate`, `--level3`):

| gate | before | after | |
|---|---|---|---|
| new folder `CD_prot`, 50 rows, rms z | 5.85 | **0.88** | the term is built from it |
| registry, training headline CD (703 rows) rms z | 5.383 | 5.387 | worse by 0.004 |
| ... `proteus-6-coast` CD0 / `store-rm-sl56a30` CA_nobase (the two configurations with a button, both training, both already under-predicted) | 3.365 / 5.037 | 3.535 / 5.130 | worse |
| registry, holdout headline CD (377 rows; no configuration has a button) | 6.143 | 6.143 | unchanged |
| CNa, Xcp, CD_nose, Cmq, Clp headlines, both splits | | | unchanged |
| **registry LOCO**, physics-only CD0 rms of ln(data/model), training | 0.2015 | 0.2026 | worse by 0.0011; `tau` +0.0002 to +0.0012 per band; CNa 0.1909 and Xcp 0.6493 unchanged; no factor accepted, as before |
| **training flights** (21): mean abs / bias | 6.50 % / +4.11 | 6.51 % / +4.15 | +0.003 point |
| training flights with a recorded launch weight (7) | 6.25 % / -0.93 | 6.22 % / -0.85 | better |
| **holdout flights** (35), one look | 11.44 % / +9.91 | 11.50 % / +10.01 | +0.06 point |
| holdout flights with a recorded launch weight (27) | 10.69 % / +8.71 | 10.77 % / +8.84 | +0.08 point |
| **subsonic recorded-weight flights** (the 13 RASAero II fixtures below Mach 1.2, both splits) | 5.10 % / +0.35 | 5.09 % / +0.50 | level |
| all recorded-weight flights below Mach 0.9 (21, both splits) | 10.23 % / +7.04 | 10.26 % / +7.17 | +0.03 point |
| flights above Mach 1.2: training (10) / holdout (6) | 6.44 / +4.99; 9.76 / +6.05 | 6.47 / +5.02; 10.01 / +6.30 | Proteus 6 |
| peak speed: training (7) / holdout (9) | 3.30 / 9.73 % | 3.28 / 9.75 % | level |
| holdout coverage of the model-form intervals, 68 / 90 %: CD0, CNa, Xcp (`--calibrate-holdout`, run once in the prototype worktree only) | not evaluated at `959d094` | 0.86 / 0.97, 0.86 / 0.96, 0.78 / 0.92 | the shipped calibration file is the `--calibrate` fit alone |
| apogee intervals (`--level3`): aero model form, and the app's band (delivered impulse -2.7 %), inside 68 / 90 %, all 50 flights; holdout 30 | 0.72 / 0.88, 0.76 / 0.92; 0.60 / 0.80, 0.67 / 0.87 | the same | median width of the app's 90 % band 39.3 -> 39.4 % of the apogee |
| `scorecard_regression` | | passed against the old `baseline.json` | then `--write-baseline`, so that `CD_prot` is held |

26 of the 56 flights have a button and move, by -0.26 to +0.75 point of apogee error: Proteus 6 +19.52 -> +20.27 %, Altus ARCAS +18.18 -> +18.79, Wildhorn +4.49 -> +4.80, Byrum -2.97 -> -2.70, the five Caliber flights +0.22 to +0.25 each, Kinsel +8.00 -> +8.17, Angelfire M1939W +8.88 -> +8.62. The other 30 have no button in their fixture.

**Reading of the gates.** The change takes 15-20 % out of the button term for aft buttons below Mach 0.8 and from Mach 1.2 up and adds 17-26 % at Mach 0.9; the term is 2-5 % of a rocket's drag. Whole-rocket data cannot see that, and where they move they move against the change because Bowshock's flights are high for other reasons (entries 19, 25 of the changelog) and its two button-bearing registry configurations are low for reasons that are not the button (a guide of unknown make on Proteus 6; store lugs stood in as buttons). Entry 8 of the changelog found the flights' optimum for this term flat between 1 and 2 times the old value. This is the situation of entry 27 (a measured term lowered, the flights worsened), ten times smaller.

**Decision.** Adopted, model change included: a measured correlation replaces an own construction. The data, the `CD_prot` quantity and the documentation close the rail-guide question against RASAero II in any case; the model change is supported by the measurement and fails no gate, and was taken on the principle that the measured term is the truth, not because anything downstream improves. The lug is not changed.

## 6. Disclosure

* **Holdout looks: one.** Two models were scored (the holdout is printed by every scorecard run): the unchanged one at `959d094` (the published numbers) and the change as adopted, in the prototype worktree and again at integration with identical numbers. `--calibrate-holdout` was run once, in the prototype worktree only; the shipped `data/aero-calibration.json` is the `--calibrate` fit alone (`holdout_evaluated: false`, as before). No variant of the model was evaluated on any flight or holdout configuration; nothing was fitted to a flight or to holdout data. `--sealed` was not run.
* **What was fitted to what.** The button tables are readings of the report's figures, made before any scorecard run. One thing was adjusted after seeing the new folder's own (training) rows: the defect function was first written as `A ln(delta/h)` and replaced by an 8-point table of the same figure because the log form overshot the curves below 0.1 of the layer. No flight result was known at that point.
* **Gates.** `scorecard_regression` passed against the old `baseline.json` (no headline beyond its slack); the baseline was then rewritten so that the new `CD_prot` headline (0.88) is held. With it the stored headlines moved to the "after" column of section 5.
* **Regenerated**: `data/aero-calibration.json`, `baseline.json`, `level3.json`, `flights-local.json`, `docs/validation.md`, the tables of `docs/accuracy.md`, `docs/flight-comparison.md`, `docs/rasaero-comparison*.md`, `tools/flight-comparison/openrocket-on-rasaero.csv`. **Not regenerated**: `docs/openrocket-comparison*.md` (the static comparison with OpenRocket; its rail-button terms move by -20 to +25 %) and prose numbers in `docs/research/*` older than this note.
* **Rules.** No OpenRocket or RASAero II code or constant was read or copied (RASAero II's coefficients are from the repository's own runs; OpenRocket's lug rule is quoted from its published documentation only). The prototype was built in a separate worktree.
* **Reading uncertainty.** Everything from the RAE report is a plot reading from a 1973 scan. The Mach 1.4 points are good to about 0.01-0.02; fig. 22's curve identities to about 15 %; the wall on which the cylinders stood is inferred.

## 7. Open

* **Transonic buttons.** The report did not test between Mach 0.8 and 1.4 and joins its ratios with a dashed line (0.77-0.79). Pallister's ARA measurements, seen only as fig. 4.14 of AGARDograph 264, give 0.54-0.61 at Mach 0.95-1.05 and 0.68-0.70 at Mach 0.8 and 1.4 (where the RAE has 0.77): the prototype may be 25-30 % high through Mach 1 and 10 % high elsewhere by that source. ARA Report 37 itself would settle it.
* **Shape.** A button is a spool, a rail guide a block (conformal or airfoiled); the data are plain cylinders. The RAE report also has stub wings and fairings (sections 4.5-4.6), not registered: they would give the airfoiled guide.
* **`cf` above 0.0022** (small rockets, forward buttons at low Reynolds number): outside the data; held.
* **The lug.** What would decide it: an open tube lying along the flow on a balance plate under a turbulent layer, at a tube Reynolds number of 1e4-1e5, lengths of 5-30 diameters; or two coasts of one weighed rocket with and without it. Until then the three weaknesses of section 4.2 are documented, not fixed.
* **Proteus 6**: no longer a rail-guide question.

## 8. Files

* `crates/bowshock-sim/src/aero/drag.rs` (`cylinder_cd`, `button_drag`), `model.rs` (call), `tables.rs` (`SkinMach::turbulent`), `mod.rs` (module doc), `tests.rs` (`a_rail_button_has_the_measured_drag_of_a_cylinder_in_a_turbulent_layer` replaces the old button test);
* `crates/bowshock-sim/tests/scorecard/{registry.rs,stats.rs,report.rs,validation_template.md}`: the `CD_prot` quantity and headline;
* `crates/bowshock-sim/tests/data/validation/gaudet-winter-rae-tm1538-cylinders/`, `.../demar-naram37-launch-lug/` (`geometry.toml`, `data.csv`, `source.md`);
* generated and written files: `docs/aero-changelog.md` entry 28.

To check: `cargo test --release -p bowshock-sim`; `BOWSHOCK_RASP_ENG="$HOME/Documents/RASAero II/rasp.eng" cargo run --release -p bowshock-sim --example scorecard -- --no-docs --compare <a scorecard.json of 959d094>`.
