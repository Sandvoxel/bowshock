# Change Log

Changes that are not released yet are fragments in [`changelog.d/`](changelog.d/), one file per change; a release folds them in here (`cargo xtask changelog release <version>`). How to add one: [`changelog.d/README.md`](changelog.d/README.md).

The aerodynamic model has its own, more detailed research log: [`docs/aero-changelog.md`](docs/aero-changelog.md).

## [Unreleased](changelog.d/)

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
