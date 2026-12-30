# Change Log

Changes that are not released yet are fragments in [`changelog.d/`](changelog.d/), one file per change; a release folds them in here (`cargo xtask changelog release <version>`). How to add one: [`changelog.d/README.md`](changelog.d/README.md).

The aerodynamic model has its own, more detailed research log: [`docs/aero-changelog.md`](docs/aero-changelog.md).

## [Unreleased](changelog.d/)

## v0.1.3 (2026-12-29)

### Added

#### Build

- Fins have an **Edge radius**, for the drag of a rounded leading edge. It matters most on fast rockets. It is written to RASAero exports too.

#### Simulate

- Record the apogee a rocket really reached with **Real apogee** in a flight's conditions. Its other flights then show **From past flights**: the simulated apogee corrected by how far the model was off.

### Accuracy

#### Flight simulation

- Apogee predictions are closer to real flights, and most come out a few percent lower. Catalogue motors now fly 2.7 % under their certified impulse, which is what published repeat tests measured, and Regular paint is 30 µm instead of 20 µm. On 68 real flights the average apogee error went from 10.8 % to 8.3 %.

### Bug fixes

#### General

- Text no longer runs together or gets cut off in several places: the motor chooser's class letters, the "max" drill depth beside Drill off, axis numbers on short Analyze plots, body names and limit labels crossed by a curve, the "Beyond flight envelope" label, and numbers on the Station Lanes ruler under its ticks or a recovery marker. Fires at now lines up with the fields around it in a narrow Inspector.

#### Build

- A booster's parachute with nothing closing the front of its tube now comes out where the stages separate, instead of warning that it has no joint to open; a solid bulkhead ahead of it still blocks that way.

#### Flight simulation

- A rocket whose motor case has no mass no longer tumbles at burnout.

#### Motors

- Animal Motor Works motors are found by their own name (J450, L1080) in the motor chooser.

#### Files and import/export

- Importing an OpenRocket file keeps a stage's own mass override. It was dropped before, so the rocket flew too light.

## v0.1.2 (2026-12-16)

### Added

#### General

- Added 1-click in-app auto-updating ("Install & restart") in Preferences > About with Ed25519-signed release manifests, SHA-256 download verification, per-OS install and relaunch, and fallback to the GitHub release page.
- Click MASS in the bottom bar to show masses in the next unit (g, kg, oz, lb).

#### Build

- Parachute inspector now shows the required canopy diameter (`Needs ≥ … for ≤ …`) right under `Canopy Ø` for the active landing-speed limit.

#### Simulate

- Clicking any Simulate threshold badge opens a compact inline popover to toggle, edit, or reset that check (or field radius) in place, respecting per-rocket overrides; clicking pin/charge warning badges opens the charge in Build; active Simulate flight warnings and shear-pin issues now appear in the bottom status strip; and `Landing by body` wraps long body names cleanly.

### Changes

#### General

- CFD is no longer part of Bowshock. The experimental CFD table, flow viewer, remote compute and their preferences are gone; the solver now lives in its own repository. Rockets and settings saved with CFD data still open, and the stored CFD data is ignored.
- Multi-series plots now highlight the hovered series closest to the cursor on both the curve and tooltip, and keep showing graph values when hovering over vertical event lines.

#### Build

- Numbers read shorter and unit fields drag in sensible steps: values show no trailing zeros (`36 in`, `0.8`), and inches drag by 0.1 in (millimetres by 0.1 mm) instead of thousandths. A value typed more precisely is kept and shown as typed, and Shift still drags 10× finer.
- Placing the `Drogue` tile from the Parts Bin now names the part `"Drogue"` (instead of `"Parachute"`).
- Ejection charge weights now default to grams (`g`, or `oz` when the user's mass unit is `oz`), the Ejection Charge inspector groups Charge/Force, Shear pins + Flight load/Pins needed, and Volume + Venting together, vent `Hole count` matches Body tube's dropdown, and the misleading green `no pins` chip on `Force` is removed.

#### Simulate

- `Landing energy` (Joules) is now off by default so `Ground hit` judges and shows landing speed only unless `Landing energy` is explicitly enabled in `Preferences > Checks`.
- Out-of-date results are easy to spot: Simulate and Analyze fade old results under an "Out of date" banner while they rerun or after a failed run.

#### Analyze

- The shaded part of the Aerodynamics, Drag and Altitude plots is labelled "Beyond flight envelope" on the plot.

#### Motors

- A malformed .rse motor file is now refused with an error naming the problem, instead of being read partly.

#### Files and import/export

- Opening an OpenRocket .ork file now checks each entry's checksum, so a damaged file is reported instead of loading wrong values.

### Bug fixes

#### Build

- Drogue and intermediate canopies are now judged against a drogue descent band (`12–35 m/s` / `40–115 ft/s`) in the Build Inspector instead of the ground-hit landing speed limit.
- Lengthening a fin's root chord keeps it flush with the bottom of its tube: the fin grows forward instead of sliding off the end, and the canvas handle sits on the leading edge.
- Legacy couplers named `"Avionics bay"` (with `bay: None`) are now recognized as avionics bays so both switch-band joints separate cleanly without requiring electronics inside.

#### Simulate

- Trajectory samples now record the rigid-body angle-of-attack CP (`Diag::cp`) so `Summary` off-rail stability agrees with the `Stability margin` plot curve at `RailExit`.
- Simulate flies a flight again as soon as its result is out of date, so a change to the rocket (such as a new deployment setting) never leaves an old result on screen.

### Internal

#### General

- About 2,800 lines of code removed: pointless tests and dead code deleted, hand-written ZIP, XML, triangulation, date and version code replaced by maintained crates, and duplicated helpers merged.

## v0.1.1 (2026-12-14)

### Added

#### Build

- Hold Ctrl (Cmd on macOS) when you start dragging a part in the 3D view or Station Lanes to carry a copy: the original stays, the copy lands where you drop it (with its fins, rings and other carried parts), and letting go of it in empty space parks the copy there. Fins, lugs, pods and internal parts copy the same way; Esc cancels. A copy keeps everything set on the original, including a motor mount's motor and delay in every configuration, so Duplicate in the part menu now does the same.
- Cross-window `Cmd+C`/`Cmd+V` and `Edit > Copy`/`Edit > Paste` for parts and stacks using custom OS clipboard type `org.bowshock.fragment` (with a short plain-text summary fallback). Pasting puts the fragment in your hand for click-to-place or ghost parking.
- Rearrange a stack without losing parts: drag a part off the rocket, or a new part, preset or saved assembly out of the parts bin, and let go in empty space and it is parked as a ghost exactly where you let go, keeping all its settings (each configuration's motors, delays and recovery timing, notes, formulas), listed as a bar in a Parked strip under Station Lanes and saved with the file. A Ctrl-drag copy parks the copy and leaves the original; Ctrl-drag a ghost to carry a copy of it. Drag a ghost back onto the rocket to place it, let go in empty space to move it, or use Unpark at end / Delete in the inspector. Dropping a part on the parts bin still deletes it.
- A motor that sticks out of the front of its mount now raises an error when the part of it inside the airframe runs into a bulkhead or ring with a smaller hole, another tube, an avionics bay, a ballast or other mass, the narrowing wall of the nose, or another mount's motor. The line names the mount and what it hits, selects the mount when clicked, and can be turned off in Preferences > Checks (Motor against solid parts).
- Tip-to-tip fin layup now uses Classical Lamination Theory (`None`, `Fiberglass 6 oz`, or `Carbon 5.7 oz`, `1–6` plies/side, `0/90°` or `±45°` weave) for flutter thickness/shear and cured mass, and generates 1:1 stepped butterfly cloth templates in PDF cutouts.

#### Analyze

- `Optimize` now supports discrete nose-cone shape optimization (`NoseShape::LIST`) in both `Best` and `TradeOff` modes, and caps candidate motors to stay clear of recovery hardware and forward internals.
- Optimize can look for trade-offs and robust designs. **Trade-off** evolves the designs that best balance the goal against liftoff mass or landing drift (NSGA-II), so you can pick your own compromise. **Robust** scores each design over 8, 16 or 32 dispersed flights: a design counts by what 90 % of its flights reach, and each constraint has to hold in 90 % of them.

### Changes

#### General

- On Windows and Linux the top bar is the window's title bar: the operating system's bar above it is gone. Drag an empty part of the bar to move the window, double-click it to maximize, right-click it for the window menu; Minimize, Maximize and Close sit at its right end, and the window resizes from its edges. In a narrow window the wordmark, then the pre-alpha chip, then the long Run label give way before the rocket's name is cut.
- `File > Export > RASAero II (.CDX1)…` moved to the global `File` menu, `File` submenus pop out as right-side flyouts, right-panel accordions allow multiple sections open at once, plot titles sit in `PANEL_TOP` above curves, empty Station Lanes keep the base ruler, click-to-place supports ghost parking, centering-ring eyebolts rotate 90° to `+Y`, parachutes default to motor ejection, `hpr_l1_cert.bowshock` binds `"Bigger motor"` to a real `I284W` configuration, and logs mirror to ANSI-colored `stderr`.

#### Build

- The parts bin offers one Coupler tile, now under INTERNAL (it is still sized to join a nose cone and the tube behind it when dropped there; search "tube coupler" finds it), and the Avionics bay moved from AIRFRAME to INTERNAL.
- Presets in the parts bin now drag and drop onto the rocket like every other tile (a click still adds them), and the bin's tiles are bigger in two columns.
- The configuration menu (bottom left) shows **Edit** and **Delete** in each configuration's row instead of behind an Actions dropdown; the last configuration's Delete is greyed, and its tooltip says why.

#### Simulate

- Simulate's flights and conditions are easier to manage. Right-click a flight to rename, duplicate or delete it (Delete works too, on the selected flights), and a rename is kept when you click away. The conditions are grouped as Rocket, then Site, Weather (wind, wind profile, turbulence, temperature) and Launch rail, each of which folds away and shows a one-line summary while folded, and the remove button that sat over them is gone. The wind profile card has a Done button at its foot, and its forecast closes with Cancel instead of a second ×.
- Simulate's conditions are easier to read. The section no longer folds away, since it is the only one under the flights. The rail has its own **Launch rail** heading: **Rail tilt** (was Launch angle, the rail's angle from vertical), **Rail leans**, which shows the bearing the rail leans toward (into the wind), and **Rail length**. Pad or air start is now **Launch from: Pad | In the air**, with a note that it is for a rocket released from a balloon or an aircraft; staging comes from the rocket's stages.

#### Analyze

- Analyze merges `Stability` into `Aerodynamics` (`Sweep: Mach | Angle (α)`), replaces `Cd` on `Aerodynamics` with `CNα`/`Cmq` (Mach) and `CN`/`Cm` (α) stability and pitch-dynamics panels, and uses plain multi-select top legend toggles with `Show all`.
- `Dispersion` now runs per Simulate flight (each flight's own weather, wind, rail, and bound configuration) with multi-select flight toggles and a `"Flight"` column in CSV/table exports; Analyze `Export` is now a direct `Export CSV` button.
- Optimize polishes with CMA-ES instead of Nelder-Mead, and a motor search flies every fitting motor first, then searches the dimensions for the best few. On the L1 example, the top speed found with a motor search rose from 396 to 564 m/s for the same 1000 designs. The plot's vertical axis now follows the goal (top speed, margin, drift or mass) instead of always showing apogee.

#### Motors

- In the motor picker (Edit configuration), the mount is chosen with a Stage 1 | Stage 2 switch, like Build | Simulate | Analyze, instead of a dropdown; a stage with several mounts shows Stage 1 · 1, Stage 1 · 2. The chosen mount and its motor show beside the switch.

### Bug fixes

#### Build

- The ejection-delay warning no longer appears when the motor's delay is already the closest it can give (a drilled or listed delay), says so when no delay setting gets close, and the issues list offers a button to apply the best delay.
- Clicking a warning now opens the inspector section that holds its fix, scrolls to the field and focuses it: the ejection delay, a fin's thickness for flutter, the motor, cluster, fin tab, deployment, bay or the stability limits. The Build health list rows and the inspector's own health chips do the same when clicked.
- Dragging a number field's grip works in every field: the Optimize ranges and targets now show the value as you drag, a Shift (fine) drag keeps its precision when released, and dragging no longer lags on Linux with a high-rate mouse (the value goes out once a frame instead of on every pointer event).

### Performance

#### Analyze

- Optimize flies its designs on every core at once: 300 designs of the L1 example take about 0.3 s instead of 2 s on a 32-core computer, and a motor search of 1000 designs 1.7 s instead of 13 s. The default budget is now 600 designs, and up to 5000.

## v0.1.0 (2026-12-13)

### Major changes

#### The first pre-alpha

This is Bowshock's first public release: a desktop app for model, high-power and sounding-rocket builders to design a rocket, fly it, and check that it will be stable and come down where expected. It is pre-alpha: expect rough edges, and check the stability margin and the apogee with another method before you fly.

- **Build** the rocket from a parts bin in a live 3D view: nose cones, tubes, transitions, fins, pods, internal parts, avionics bays and materials, with the CG, CP and stability margin always on screen and health checks that flag problems as you go.
- **Motors** from the ThrustCurve.org catalogue (or your own `.eng`/`.rse` files), clusters and stages, and several motor configurations per rocket.
- **Recovery**: deployment events, where the rocket splits, ejection charges sized with shear pins and vent holes.
- **Simulate** six-degree-of-freedom flights for your launch site, rail and wind: plots, a map of where every section lands, a 3D replay and a per-phase table, with uncertainty ranges.
- **Analyze** stability and drag against Mach number and angle of attack, the drag breakdown, fin flutter and Monte Carlo dispersion, and **Optimize** dimensions or the motor for a goal such as a target apogee.
- **Files**: one `.bowshock` document per rocket with its undo history, crash recovery, OpenRocket `.ork` import and export, OBJ/STL models, a PDF design report with full-size templates, CSV, and RASAero II `.CDX1` export.
- **Eight example rockets** under File > Examples, from a low-power Lark to a minimum-diameter Mach 2 rocket.

Installers for macOS, Windows and Linux are attached below; they are not signed yet (see the guide's Getting started for the first-launch steps). The user guide for this version is at https://sandvoxel.github.io/bowshock/v0.1.0/.

#### Bowshock is now licensed under the AGPL-3.0-or-later

Bowshock moves from MIT or Apache-2.0 to the GNU Affero General Public License v3.0 or later. You can still use, change and share it for any purpose, including commercial use; anyone who distributes it, or offers a modified version over a network, must publish their source under the same licence. The bundled ThrustCurve.org motor data is credited separately and is not covered by the licence.

### Added

#### General

- Preferences > About shows the version, checks GitHub for a newer release (at start-up, or with Check now; switchable), and links to the download page. Nothing is installed automatically.
- The first launch shows a welcome window: pick units (a named set or a custom mix), theme, Build view and the update check, then start with the example rocket, a blank rocket or a file. The update check waits for your answer. `bowshock --welcome` shows it again on any start, for testing.
- A PRE-ALPHA chip in the top bar says the predictions are to be verified independently before flight; an UPDATE chip appears there when a newer release is out.
- Help > Found an issue… sends a bug report or feedback straight to the Bowshock team, only when you press Send, with the recent log and your rocket if you choose. GitHub, Copy and Save are there too, and after a crash Bowshock offers the form with the crash log attached.
- Six new example rockets under File > Examples: a low-power Lark (C6-5), a cluster of three H70Ws, an L2 dual-deploy (J415W), an L3 certification rocket (M1297W), a sounding rocket with a boattail (L1150R) and a minimum-diameter Mach 2 rocket (K1440). Each uses avionics bays, sized ejection charges with shear pins, several motor configurations and stored flights where they fit.

#### Build

- Fins have a Flutter section in the inspector: the flutter margin next to the thickness, height, material, shear modulus and plain or tip-to-tip layup that set it.
- The first part placed on an empty rocket offers its starting size at the top of the inspector: one click on a stock diameter (or a typed one) sizes it with its proportions kept, and a body tube can get a motor tube that fits. An empty rocket now suggests the body tube first.
- Rail buttons and launch lugs go on as a single copy whatever the symmetry count, and **Preferences > Editor** sets the symmetry count and angle snap Build starts with.
- Rail buttons and launch lugs snap in line: one added or moved lands at the same angle round the tube as the ones already on the rocket.
- Preferences > Editor > Build view sets how the Build view opens when Bowshock starts: 2D or 3D, and Solid, Cutaway or X-ray.

#### Analyze

- Analyze > Optimize searches the rocket's dimensions for a goal: highest, lowest or a target apogee, highest or lowest speed, a target stability margin, the shortest landing distance or the lowest mass, within limits you set on stability margin, rail exit speed, Mach, flutter margin and apogee; the rocket's stable margin and the flutter limit are on from the start. Every candidate is a full flight. Choose up to 12 dimensions (fin span, fin sweep and nose length to start with); **Common sizes** keeps tubes, motor diameters and fin sheets to stock sizes, and **Optimize motor** also tries the motors that fit the mount, filtered by impulse class. The results plot apogee against mass or landing drift and rank the designs; **Apply** changes the rocket in one undo step.

#### Files and import/export

- A tidier File menu: Open recent, Examples, Import and Export fold out the items under them, one group at a time. Cmd/Ctrl+E still opens the default example, and BOWSHOCK_EXAMPLE=<id> picks another.
- The fin marking guide is now a cutting guide: wrapped round the tube with its bottom edge on the aft end, it shows each through-the-wall fin's slot to size to cut out, the roots of surface-mounted fins, rail buttons and lugs, and a taped overlap. A new **Fin marking table** lists every mark's distance round the tube from the first fin, for a flexible tape measure. Templates tiled over several sheets have a cut line on one sheet and a matching dashed line with numbered ticks on the next, to line them up and tape them.
- Print just the cutouts of the parts you select: **File > Export > Cutouts of selection (PDF)…**, or **Print cutouts…** in the part's **⋯** menu, makes a PDF with only their full-size templates (fins, rings and bulkheads, nose and transition patterns, and the marking guide of a tube whose fins are selected).

### Changes

#### General

- A **Feedback** button in the status bar opens the bug report form. Bug reports now carry a step-by-step log of what you did before the problem: the actions you took, each edit with the values it changed, flight and analysis results, downloads, and the notices you saw (your home folder is removed from paths).

#### Build

- Fin tabs fit between the centering rings: a new tab takes the longest stretch of the root over the motor mount that is clear of the rings, and keeps filling that gap as rings, fins or the mount move. A tab you size yourself stays as set unless a ring is moved onto it; **To mount** fits any tab between the rings again.
- A redesigned Ground tests window: each charge is marked Tested or Untested, a click on a step of the ladder logs a shot, **Use** puts a passing charge on the rocket, and **Copy sheet** copies a printable field checklist. Each ejection charge has a Ground tests section in the inspector, and the rocket's inspector has a Recovery section with how many charges are tested and a button to the window. View > Ground tests… is greyed out while the rocket has no ejection charges.

#### Analyze

- Analyze plots keep a legend of the configurations above them: click one to show it alone, click again to bring the others back. The active configuration draws on top, the dashed limit lines carry their labels, and the flutter speed axis starts at zero.

#### Motors

- The motor chooser lists by size properly: **Fits** shows motors of the mount's diameter (it used to list every narrower motor too), a new **+ Adapter** adds motors one size down that an AeroPack adapter holds, and **Any** shows every size. Motors may stick out of the top of the motor tube up to the first bulkhead, avionics bay or the nose, so a long motor no longer reads as too long for a short tube; the simulation's motor-fit warning follows the same rule.

### Accuracy

#### Aerodynamics

- The free-flight Basic Finner data are taken from their source report (DREV-TM-9703 Table VIII) with each shot's own uncertainty; shots whose lift the fit held fixed are no longer scored.
- Supersonic boattail drag is solved with the method of characteristics: supersonic drag of the wind-tunnel models 9.0 % from the data on average, against 12.8 % before.
- A conical nose now lifts as the yawing cone above Mach 1 (NACA Report 1328), instead of slender-body theory: supersonic centre of pressure 0.24 cal from the wind-tunnel data on average, against 0.26 before.
- The low-speed boundary-layer lift of a long body (Hoerner) fades out between Mach 1.0 and 1.4, as in the Aeroprediction code AP09: long supersonic rockets are no longer given too much body lift.

### Bug fixes

#### General

- Preferences > About > **Report a bug** opens the in-app bug report form (the same as Help > Found an issue…) instead of a GitHub issue page.
- The L1 certification example no longer shows a fin-flutter error: its fins are 1/8 in G10 fiberglass instead of plywood.
- Crowded rows no longer wrap or overlap their text on small windows: the Analyze bar's notes ("how this is estimated", "beyond the flight") are cut short with … instead of pushing Export and ? off the edge, collapsed sections' summaries ("Site and atmosphere") stay on one line, and long dropdown choices stop before the ▾ instead of running under it.
- The bug report form closes once a report is sent, with a thank-you notice, so the same report can't be sent twice; if sending fails it stays open with the error to try again.
- The top bar no longer hides the rocket's name in a narrower window: the Build / Simulate / Analyze switch moves aside, then the wordmark goes, before the name is shortened. The window has a minimum size, so the bar always fits.
- The two-stage example no longer flutters or flies under-stable: fiberglass fins, a larger booster fin set and nose ballast (1.6 calibers).
- On Windows, Bowshock now keeps its settings, assembly library, downloaded motors and crash-recovery files in `%USERPROFILE%\.config\bowshock`; before, it found no home folder there and kept none of them.

#### Motors

- The motor chooser's table no longer runs its columns together (in imperial units especially) or loses the motor names on a small window: narrower windows drop the burn time, then thrust, then delays, which the detail pane still shows. Warning chips in the detail pane no longer spill out of their box.

#### Files and import/export

- Double-clicking a `.bowshock` or `.bowasm` file in Finder now opens it in Bowshock on macOS, whether the app is closed or already running.

### Packaging

#### Installers

- Installers for macOS (universal `.dmg`), Windows (`.exe` setup and `.msi`) and Linux (`.deb`), built with cargo-packager on every `v<version>` tag. Unsigned for now: on macOS open the app with right-click > Open the first time; Windows shows a SmartScreen warning.
- The macOS app is signed as a whole (ad hoc), so a downloaded copy opens through **System Settings › Privacy & Security › Open Anyway** instead of being reported as damaged.

### Documentation

#### General

- The accuracy pages measure Bowshock against wind-tunnel data and real flights only.

#### Motors

- The motor data is credited to ThrustCurve.org (John Coker) in Preferences > About.

### Internal

#### General

- CI runs the whole release suite in parallel jobs: lint, the tests of every crate, the cfd, parts and server feature builds, and all four drive smoke scripts.
- A GitHub release's notes are its version's section of CHANGELOG.md (`cargo xtask changelog notes <version>`); a tag without one fails before the installers are built.
