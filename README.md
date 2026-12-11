<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="guide/src/images/banner-dark.png">
    <img src="guide/src/images/banner-light.png" alt="Bowshock" width="600">
  </picture>
</p>

**Design, fly and analyze rockets.** Bowshock is a desktop app for model, high-power and sounding-rocket builders: assemble the
rocket from a parts bin in a live 3D view, fly it in a six-degree-of-freedom simulation, and check its stability, drag, fin flutter
and where it will land.

![Bowshock's Build screen with the L2 dual-deploy example in cutaway](guide/src/images/hero.png)

> **Pre-alpha.** Bowshock's predictions have not been validated for flight safety. Check the stability margin and the apogee with
> another tool or by hand before you fly.

**[User guide](https://sandvoxel.github.io/bowshock/main/)** · **[Download](https://github.com/Sandvoxel/bowshock/releases)** ·
**[Accuracy](docs/accuracy.md)** · **[Report a bug](https://github.com/Sandvoxel/bowshock/issues/new)**

## Install

Download the installer for your computer from the [releases page](https://github.com/Sandvoxel/bowshock/releases): a `.dmg` for macOS
(Apple silicon and Intel), a setup `.exe` or `.msi` for Windows, a `.deb` for Debian and Ubuntu. The installers are not signed yet:
on macOS open Bowshock the first time with right-click > **Open**; on Windows choose **More info > Run anyway**.

To build from source you need a recent stable [Rust](https://rustup.rs) toolchain:

```sh
git clone --recurse-submodules https://github.com/Sandvoxel/bowshock
cd bowshock
cargo run --release -p bowshock
```

## What it does

![Simulate: plots, results and the flights of the L3 example](guide/src/images/simulate-plots.png)

- **Build** a rocket from a parts bin: nose cones, tubes, transitions, boattails, fins of any planform and cross-section, motor mounts
  and clusters, avionics bays, recovery gear, ballast. A 3D view with cutaway, X-ray and exploded modes, handles on every dimension,
  and Station Lanes that line every part up by position. The CG, CP and stability margin are always on screen.
- **Choose motors** from the bundled [ThrustCurve.org](https://www.thrustcurve.org) catalogue, with your rocket's apogee and
  rail-exit speed for each candidate; several configurations per rocket; staging and clusters.
- **Plan recovery:** drogue and main deployment, which joint opens, black-powder charges sized for your shear pins, a ground-test
  plan and log.
- **Simulate** flights at real launch sites with wind profiles or a forecast; plots, a map of where every piece lands, a 3D replay,
  90 % ranges on every result, and a Monte Carlo dispersion study.
- **Analyze** stability and drag against Mach number and angle of attack, a drag breakdown, fin flutter, and the effect of altitude;
  overlay OpenRocket or RASAero II exports.
- **Files** that carry their own motors and materials, crash recovery, undo that survives reopening a file, OpenRocket import and
  export, 3D model and image export, and a PDF report with full-size templates for fins, rings and cones.

Eight example rockets ship with the app (**File > Examples**), from a low-power Lark to a Mach 2 minimum-diameter rocket.

## How accurate is it?

Against published wind-tunnel and free-flight measurements, Bowshock is closer than RASAero II in 30 of 43 configuration and
quantity cases, level in 4, and further in 9. Where RASAero II places the centre of pressure better, Bowshock errs on the safe side
(less stability than the rocket has). On flights with recorded apogees Bowshock averages 6 % error (RASAero II 5 %); on supersonic
flights 8 % (RASAero II 5 %). Details: [the guide's Accuracy chapter](guide/src/accuracy.md), [docs/accuracy.md](docs/accuracy.md)
and [docs/rasaero-head-to-head.md](docs/rasaero-head-to-head.md).

## Contributing

Bug reports and pull requests are welcome.

- Checks: `just ci` runs formatting, clippy, the tests and the headless UI smoke tests (`just --list` shows the rest).
- Every change a user would notice gets a changelog fragment: `cargo xtask changelog new` (see
  [changelog.d/README.md](changelog.d/README.md)). Released changes are in [CHANGELOG.md](CHANGELOG.md).
- The guide's screenshots are made by scripts: `tools/docs-shots.sh` regenerates them; `tools/readme-banner.py` draws the banner.
- The architecture of the app is described in [crates/bowshock/src/ARCHITECTURE.md](crates/bowshock/src/ARCHITECTURE.md); the
  [roadmap](ROADMAP.md) lists what is next.

| Crate | What it is |
| --- | --- |
| [`bowshock`](crates/bowshock) | the desktop app |
| [`bowshock-model`](crates/bowshock-model) | the rocket document: parts, materials, configurations, recovery, the file format, OpenRocket import |
| [`bowshock-sim`](crates/bowshock-sim) | aerodynamics, flight simulation, dispersion, fin flutter |
| [`bowshock-motors`](crates/bowshock-motors) | motor files and the ThrustCurve.org catalogue and client |
| `bowshock-app-core`, `bowshock-build`, `bowshock-simulate`, `bowshock-analyze`, `bowshock-chrome`, `bowshock-ui` | the app's screens and shared state |
| [`bowshock-core`](crates/bowshock-core), [`bowshock-cfd`](crates/bowshock-cfd/README.md) | the experimental CFD solver ([developer guide](guide/src/library/index.md)) |

## Licence

Bowshock is free software under the [GNU Affero General Public License v3.0 or later](LICENSE). You may use, study, modify and share
it for any purpose; if you distribute it, or offer a modified version to others over a network, you must publish your source under
the same licence. Motor data is courtesy of [ThrustCurve.org](https://www.thrustcurve.org) and is not covered by this licence.
