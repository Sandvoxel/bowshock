# Getting started

## Install and run

Bowshock is built from source with a recent stable Rust toolchain (Cargo fetches the pinned iced revision and, with the `cfd`
feature, the pinned Luma revision from git).

```sh
git clone https://github.com/Sandvoxel/bowshock
cd bowshock
cargo run --release -p bowshock                 # open the app
cargo run --release -p bowshock -- --example    # open with the example rocket loaded
cargo run --release -p bowshock --features cfd  # with the experimental CFD solver compiled in
```

Installers are built with cargo-packager (`cargo install cargo-packager`, then `cargo packager --release -p bowshock`): a `.dmg` on macOS, `.exe` and `.msi` on Windows, `.deb` and AppImage on Linux, written to `target/dist/`.

Command-line forms (the usage text of `crates/bowshock/src/main.rs`, printed when the arguments match none of them):

| Command | Does |
| --- | --- |
| `bowshock [--example]` | open the app, optionally with the example rocket |
| `bowshock <file>` | open the app on a `.bowshock`, an OpenRocket `.ork`, or an assembly's `.bowasm` |
| `bowshock import <file.ork> <out.bowshock>` | convert an OpenRocket design without opening the app; warnings go to stderr |
| `bowshock drive [--example] <script> [out-dir]` | run a UI script headless and save screenshots (used for tests) |
| `bowshock gallery [script [out-dir]]` | the widget gallery |
| `bowshock icons <out-dir>` | write `bowshock.ico` and `bowshock.icns` |

## The first five minutes

1. Press **Ctrl/Cmd+E** (File > Open example) to load an example rocket, or start from an empty document.
2. On **Build**, drag a part from the parts bin on the left onto the rocket. The bin's rail picks a category (Airframe, Fins &
   guides, Internal, Recovery, Mass, Motors, Presets); `/` searches.
3. Click a part and change a dimension by dragging its handle in the viewport or typing in the inspector on the right. Both write
   the same number.
4. Watch the stability margin and the CG (blue) and CP (red) markers. Set a motor in the motor chooser (**Ctrl/Cmd+L**), which
   searches the bundled ThrustCurve.org catalogue and shows how your rocket flies with each motor.
5. Switch to **Simulate** and press **F5** (Run all). Switch to **Analyze** to sweep Mach number or angle of attack, or to run the
   dispersion study.
6. **Ctrl/Cmd+S** saves a `.bowshock` file.

Settings (units, theme, how parts are placed) are kept per user, not per document: [Preferences](preferences.md). The folders
the app reads and writes are listed in [Import and export](import-export.md#where-your-data-lives).
