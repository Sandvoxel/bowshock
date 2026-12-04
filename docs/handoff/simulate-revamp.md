# Handoff: Simulate screen revamp

Pick-up notes for the next agent. Read this, then `crates/bowshock/src/ARCHITECTURE.md` and the module docs of
`crates/bowshock/src/simulate/`.

## Goal (from the user)

> "Revamp the sim tab to make things a bit clearer. It feels kind of cramped now, and it doesn't feel like there is much
> freedom in what you are being shown."

Today the Simulate screen is three tight columns: flights + conditions (left), an events strip and three stacked linked plots
(centre), and a long results column with a small ground-track map squeezed in at the bottom (right).

## Decisions already made (do not re-ask)

**Layout: "Big main view + switcher".**

```
┌Flights─┐┌ apogee 583m · max v 171 · lands 173m ┐┌Summary┐
│Nominal ││[Plots][Map][3D][Table]───────────────┤│▸Apogee│
│Windy   ││                                      ││▸Ascent│
│▸Conds  ││        one big view                  ││▸Recov.│
│        ││   (any variable vs any, or map)      ││▸Bodies│
│        ││                                      ││       │
└────────┘└──────────────────────────────────────┘└───────┘
```

- Left: the flights list, with Conditions as a collapsible drawer under it (one flight or several selected, as today).
- Top: a compact strip of key numbers for the selected flight (apogee, max velocity, landing distance, descent rate…).
- Centre: ONE large view with a switcher: **Plots / Map / 3D / Table**.
- Right: the detailed summary as collapsible cards (Apogee, Ascent, Recovery, per-body landings…), panel collapsible.

**Freedoms wanted (all four were picked):**

1. **Plot any variable.** Any quantity against time, altitude or another quantity, several series, more than one axis, saved
   custom views.
2. **Compare flights.** Overlay several flights or configurations on the plots and map, with a difference table.
3. **Bigger map / 3D replay.** A full-size ground track with every body, its ellipse and the wind; a 3D replay of the flight
   with the rocket's attitude.
4. **Event / phase breakdown.** A clear per-phase table (boost, coast, drogue, main, each separated body) with times, speeds
   and drift contribution.

## Suggested phases (one branch, `sim-revamp`, off `main`)

- **Phase A: layout.** Conditions drawer, key-numbers strip, the view switcher, collapsible summary cards, the big **Map**
  view (all bodies, 95 % ellipses, wind arrow, field circle, pad), and the **Table** view (per-phase breakdown). Plots view =
  today's linked plots, given the room.
- **Phase B: freedom in plots + compare.** Surface the existing source picker and overlays properly (see below); add
  x-axis choice (time / altitude / any quantity), second y-axis, saved named views; compare overlays on the Map and a
  difference table in the Table view.
- **Phase C: 3D replay.** Replay of the trajectory with attitude, a time scrubber linked to the plots' crosshair and the map
  marker. Reuse the Build viewport's mesh and camera (`crates/bowshock/src/viewport/`) rather than a new renderer.

## What already exists: build on it, don't rebuild it

| File | What it is |
| --- | --- |
| `simulate/mod.rs` (~1.3k lines) | The screen: state, messages, update, view; flights list + conditions left, events strip + linked plots centre, results + ground track right. |
| `simulate/left.rs` | FLIGHTS list (compare checkboxes) and CONDITIONS (one or several flights), Run / Run all. |
| `simulate/plots.rs` | Turns runs into the linked plots (any sources, several flights overlaid) and the ground tracks. |
| `simulate/layout.rs` | Which sources each plot panel draws (`PlotLayout`, **stored in the document**), presets, edits. Pure, tested. |
| `simulate/channels.rs` | Every quantity a flight records per sample (`bowshock_sim::Sample`), named, grouped, with units. |
| `simulate/picker.rs` | Searchable source picker (Position, Velocity, Acceleration, Aerodynamics, Forces, Mass & balance, Atmosphere, Recovery): choose a panel's source or add a series. |
| `simulate/results.rs` | Right column: 01 APOGEE / 02 ASCENT / 03 RECOVERY (incl. "Landing by body"), comparison mode, ground track (04). Every number moves the plots' crosshair. |
| `simulate/flight.rs` | A flight = name + `Spec` (stored as `FlightDef` in the document) + last result; dispersion tolerances; `MAX_GROUND_HIT`. |
| `simulate/forecast.rs` | Open-Meteo wind forecast for the wind profile. |
| `simulate/{format,keys,sites}.rs` | Number formatting, held-modifier tracking for list clicks, built-in launch sites. |
| `simulate/tests.rs` | ~1.2k lines of screen tests. Keep them passing; update expectations only where the layout legitimately changed. |

So "plot any variable" and "compare flights" are partly there already (source picker, `+ series`, compare checkboxes). The
problem is room and discoverability as much as capability.

The sim side (`crates/bowshock-sim/src/flight/`) now flies **separated bodies** after recovery events (`descent.rs`,
`BranchKind::Body`); results carry per-body landing, descent rate per phase, landing speed. Dispersion records every body's
landing with its own 95 % ellipse. Use these in the Map and Table views.

## How to work in this repo

- Branch off `main` (`git switch -c sim-revamp main`). **Never push, and only commit when the user asks** (they usually do
  at the end of a chunk). Commit messages end with
  `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
- **Screenshots are required for UI work.** The app has a headless driver:
  `BOWSHOCK_ASSEMBLIES_DIR=/tmp/<scratch> cargo run -q -p bowshock -- drive --example <script> <out-dir>`.
  Scripts are in `crates/bowshock/scripts/*.drive`; syntax in `crates/bowshock/src/drive.rs` (`viewport 1280x800`,
  `scale 1|2`, `click "Text"`, `click (x, y)`, `move`, `press`/`release`, `type`, `screenshot name.png`).
  **Always set `BOWSHOCK_ASSEMBLIES_DIR` to a scratch dir** or a run can write into the user's assemblies library.
  F5 / the Simulate button runs flights; open other rockets with `BOWSHOCK_OPEN=<file>`. A dual-deploy fixture can be
  written with `BOWSHOCK_WRITE_DUAL=/tmp/x/dual.bowshock cargo test -p bowshock --bin bowshock write_the_dual_deploy_fixture -- --ignored`.
  View PNGs with the Read tool (crop with `sips -c H W --cropOffset Y X in.png --out out.png`) and iterate. Check dark and
  light theme, and a narrow window (e.g. 1280×800) as well as a wide one.
- **Checks before handing back** (both cargo feature configurations):
  - `cargo test -q -p bowshock --bin bowshock` and `cargo test -q -p bowshock --bin bowshock --features cfd`
  - `cargo test -q -p bowshock-sim -p bowshock-model`
  - `cargo clippy -q --workspace --all-targets -- -D warnings` and
    `cargo clippy -q -p bowshock --all-targets --features cfd -- -D warnings`
  - `cargo +stable fmt --all`
- The Build screen is now vertical (nose up) with Station Lanes beside the viewport; keep the Simulate screen visually
  consistent with it (tokens in `crate::theme` / `crate::tokens`, widgets in `crate::widgets`, segmented controls, MONO for
  numbers).
- CFD is behind the `cfd` cargo feature + Preferences > Experimental; Simulate's "Drag: Extended / CFD table" selector is only
  shown when CFD is on (`ctx.cfd_enabled()`). Keep it that way.

## Known open issues (not part of this task, but don't be surprised)

- **Lanes stay empty after Cmd+E** in the windowed app (reported by the user). A test sending the real Cmd+E key shows the
  document and the lanes' scene are correct, so the suspicion is a redraw issue in the real window; not reproducible headless.
- The Analyze tab's **Optimize** analysis is parked (code present, not in `Analysis::ALL`), by an earlier decision.
- Dispersion is internally consistent but **not validated against real flights**; see `docs/research/descent-and-drift.md`.

## Open questions to settle with the user as you go

- Default view when a flight finishes: Plots or Map?
- Should saved plot views live in the document (like `PlotLayout` does today) or in user settings (shared across rockets)?
- 3D replay: real-time playback speed controls, or scrub only?
