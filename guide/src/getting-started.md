# Getting started

## Install

Download the installer for your computer from the [releases page](https://github.com/Sandvoxel/bowshock/releases).

| Computer | File | Notes |
| --- | --- | --- |
| macOS (Apple silicon or Intel) | `Bowshock_<version>_universal.dmg` | Open it and drag Bowshock to Applications. |
| Windows | `bowshock_<version>_x64-setup.exe` | Installs for you only, with no administrator prompt. An `.msi` is also provided. |
| Linux (Debian, Ubuntu and similar) | `bowshock_<version>_amd64.deb` | `sudo apt install ./bowshock_<version>_amd64.deb` |

The installers are not signed yet, so the first launch needs one extra step:

- **macOS:** right-click Bowshock in Applications, choose **Open**, then **Open** again. After that it opens normally.
- **Windows:** if SmartScreen says it protected your PC, click **More info**, then **Run anyway**.

Bowshock checks for a newer release when it starts and shows an **UPDATE** chip in the top bar when there is one. See
[Preferences](preferences.md#about-and-updates).

### Building from source

You need a recent stable [Rust](https://rustup.rs) toolchain.

```sh
git clone --recurse-submodules https://github.com/Sandvoxel/bowshock
cd bowshock
cargo run --release -p bowshock
```

The motor and parts catalogues come from the `data/` submodule; in an existing checkout without it, run `git submodule update --init`.

## Your first five minutes

![The File menu with the examples expanded](images/examples-menu.png)

1. **Open an example.** **File > Examples** lists eight rockets, from a low-power Lark to a Mach 2 minimum-diameter rocket.
   **Cmd/Ctrl+E** opens the L1 certification rocket. The examples use most of what Bowshock can do, so they are a good place to look
   around.
2. **Look at the rocket.** The Build screen shows it in 3D. Right-drag to orbit, scroll to zoom. The CG (blue) and CP (red) markers
   and the stability margin in the status bar follow every change.
3. **Change something.** Click a part to select it. Drag a handle in the 3D view or type a number in the inspector on the right;
   both change the same dimension. Watch the margin move.
4. **Fly it.** Switch to **Simulate** and press **F5**. Each stored flight is flown and its apogee, speeds and landing appear on the
   right.
5. **Save.** **Cmd/Ctrl+S** saves a `.bowshock` file.

To start your own rocket, use **File > New** and drag parts from the parts bin on the left: a nose cone first, then body tubes,
then fins. [Building a rocket](building.md) explains the rest.

Settings such as units and theme belong to you, not to the rocket file: see [Preferences](preferences.md).
