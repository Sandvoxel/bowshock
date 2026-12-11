# Bowshock

Bowshock is a desktop app for designing a model, high-power or sounding rocket, flying it and checking whether it is stable and
where it will land. Build the rocket from a parts bin in a live 3D view, fly it in a rigid-body flight simulation, and sweep its
aerodynamics, stability, fin flutter and landing dispersion. It is written in Rust (UI: [iced](https://github.com/iced-rs/iced)).

Guide: <https://sandvoxel.github.io/bowshock/> (source in [`guide/`](guide/src/introduction.md)).

## Build and run

You need a recent stable Rust toolchain. Installers (macOS `.dmg`, Windows `.exe` and `.msi`, Linux `.deb`) are built
with [cargo-packager](https://github.com/crabnebula-dev/cargo-packager): `cargo packager --release -p bowshock` (configuration in
`crates/bowshock/Cargo.toml`); a `v<version>` tag builds them all in `.github/workflows/release.yml`. The bundled data (the motor and parts catalogues, the parts bin's tiles and the presets, all as editable text)
is the [`bowshock-data`](https://github.com/Sandvoxel/bowshock-data) submodule at `data/`: clone with
`git clone --recurse-submodules`, or run `git submodule update --init` in an existing checkout. The build packs the catalogues
from it (see `data/README.md`), so editing a data file is a normal rebuild.

```sh
cargo run --release -p bowshock                   # open the app
cargo run --release -p bowshock -- --example      # open with the example rocket loaded (also Ctrl/Cmd+E in the app)
cargo run --release -p bowshock --features cfd    # with the experimental CFD solver compiled in (see below)
```

Command line (the usage text of `crates/bowshock/src/main.rs`):

| Command | Does |
| --- | --- |
| `bowshock [--example]` | open the app, optionally with the example rocket |
| `bowshock <file>` | open a `.bowshock` document, an OpenRocket `.ork`, or an assembly's `.bowasm` |
| `bowshock import <file.ork> <out.bowshock>` | convert an OpenRocket design; what could not be carried over is listed on stderr |
| `bowshock export-ork <file> <out.ork>` | write a `.bowshock` (or `.ork`) as an OpenRocket design; what OpenRocket cannot hold is listed on stderr |
| `bowshock drive [--example] <script> [out-dir]` | run a UI script headless and save screenshots (used for tests; see `crates/bowshock/src/drive.rs`) |
| `bowshock gallery [script [out-dir]]` | the widget gallery |
| `bowshock icons <out-dir>` | write `bowshock.ico` and `bowshock.icns` |

`just ci` runs fmt, clippy, tests, the CFD tests and the headless UI smoke (`just --list` shows the rest).

## What it does

**Build**
- Parts bin (airframe, fins and guides, internal, recovery, mass, motors, presets) with drag and drop or click to place.
- An upright 3D viewport with Solid, Cutaway, X-ray and Exploded views, handles for every dimension, and an inspector that edits
  the same numbers.
- Station Lanes: every part and system on a station ruler, with a name column and a legend that filters systems.
- Couplers, fin fillets (curved or straight), reusable assemblies with a library and a shelf, motor configurations and stages.
- Recovery: where the rocket splits, what is tied together (joints and tethers), the bodies that fall together after each deploy event.
- CG, CP and the stability margin always on screen; undo and redo for every edit.

**Simulate**
- Stored flights and configurations, launch site and rail, constant, layered or forecast wind (Open-Meteo), turbulence.
- RK4 rigid-body flight with pitch, yaw and roll dynamics, staging with dropped stages flown on their own, flights you can compare,
  a ground track and a Monte Carlo dispersion run.

**Analyze**
- Aerodynamics (static margin, CP and CG, drag against Mach), stability against angle of attack, drag breakdown, fin flutter and
  dispersion, by the **Barrowman** or **Extended** (body lift and induced drag) method, with overlays of OpenRocket and RASAero II
  CSV exports.
- **CFD table** (experimental, see below).

**Files**
- Open and save `.bowshock`; import and export OpenRocket `.ork`; export OBJ or STL, PNG images, CSV, and a PDF design report with full-size
  printable templates (fin outlines, rings, cone patterns).

## File formats

| Extension | What it is |
| --- | --- |
| `.bowshock` | the rocket document (binary: `BOWSHOCK` magic, version, deflated CBOR) |
| `.bowasm` | one reusable assembly in the library |
| `.ork` | an OpenRocket design: import, and File > Export OpenRocket (.ork) |

## Your data

Per-user files live in `~/.config/bowshock/`: `settings.json`, `recent.txt`, `motors/` (downloaded and your own `.eng` files),
`assemblies/` and `presets/`. Environment overrides: `BOWSHOCK_SETTINGS_FILE`, `BOWSHOCK_RECENT_FILE`, `BOWSHOCK_MOTORS_DIR`,
`BOWSHOCK_ASSEMBLIES_DIR`, `BOWSHOCK_PRESETS_DIR`, `BOWSHOCK_THRUSTCURVE_API`. The app works offline except for the ThrustCurve.org
motor search, the wind forecast and remote CFD compute.

## CFD is experimental

A plain build has no CFD solver, no GPU stack ([Luma](https://github.com/flipnoteman/Luma)) and no CFD screens. Build with
`--features cfd` and tick **Preferences > Experimental > CFD** (headless: `BOWSHOCK_EXPERIMENTAL_CFD=1`) to get the **CFD table**
method (axisymmetric RANS drag and 3D Euler stability, locally or on remote GPUs over SSH) and the flow viewer. Documents with CFD
tables load and save unchanged either way. The solver is validated against published data, with measured errors, but the fin and
motor-on models are limited; maturing it is on the [roadmap](ROADMAP.md).

## Crates

| Crate | What it is |
|---|---|
| [`bowshock`](crates/bowshock) | the desktop app ([architecture](crates/bowshock/src/ARCHITECTURE.md), [design kit](crates/bowshock/design/README.md)) |
| [`bowshock-model`](crates/bowshock-model) | the rocket document: parts, materials, mass and CG, configurations, stages, recovery, assemblies, the `.bowshock` format, the OpenRocket importer |
| [`bowshock-sim`](crates/bowshock-sim) | Barrowman aerodynamics, flight simulation, sweeps, dispersion, fin flutter; `from_model` maps a document onto it |
| [`bowshock-motors`](crates/bowshock-motors) | RASP `.eng` and RockSim `.rse` parsers, the bundled ThrustCurve.org catalogue and a ThrustCurve.org client |
| [`bowshock-core`](crates/bowshock-core) | the CFD drag library behind the CFD table ([library guide](guide/src/library/index.md)) |
| [`bowshock-cfd`](crates/bowshock-cfd/README.md), [`bowshock-reference`](crates/bowshock-reference/README.md) | the Euler / RANS solvers (CPU and Luma GPU) and the reference solutions they are validated against |
| `bowshock-remote`, `bowshock-worker` | remote CFD solves over SSH |
| `bowshock-cases`, `bowshock-gpu-cases`, [`bowshock-validate`](crates/bowshock-validate/README.md) | validation cases and drivers |

More: [roadmap](ROADMAP.md), [how accurate Bowshock is](docs/accuracy.md), [comparison with OpenRocket](docs/openrocket-comparison.md),
[like-for-like flight comparison](docs/flight-comparison.md),
[descent and drift research](docs/research/descent-and-drift.md), [aerodynamics references](docs/aero-references.md).

## License

Bowshock is free software under the [GNU Affero General Public License v3.0 or later](LICENSE) (AGPL-3.0-or-later). You may
use, study, modify and share it, for any purpose; if you distribute it, or offer a modified version to others over a network, you
must make your source available under the same licence. Bundled motor data is courtesy of
[ThrustCurve.org](https://www.thrustcurve.org) and is not covered by this licence.
