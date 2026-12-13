# Getting started

## Install

Download the installer for your computer from the [releases page](https://github.com/Sandvoxel/bowshock/releases).

| Computer | File | Notes |
| --- | --- | --- |
| macOS (Apple silicon or Intel) | `Bowshock_<version>_universal.dmg` | Open it and drag Bowshock to Applications. |
| Windows | `bowshock_<version>_x64-setup.exe` | Installs for you only, with no administrator prompt. An `.msi` is also provided. |
| Linux (Debian, Ubuntu and similar) | `bowshock_<version>_amd64.deb` | `sudo apt install ./bowshock_<version>_amd64.deb` |

The installers are not signed yet, so the first launch needs one extra step:

- **macOS:** open Bowshock once and close the message that Apple could not verify it. Then go to **System Settings › Privacy & Security**, scroll to the message about Bowshock and click **Open Anyway**, then confirm with your password. After that it opens normally. (On macOS 14 and earlier, right-click Bowshock in Applications and choose **Open** instead.)
- **Windows:** if SmartScreen says it protected your PC, click **More info**, then **Run anyway**.

Bowshock checks for a newer release when it starts and shows an **UPDATE** chip in the top bar when there is one. See [Preferences](preferences.md#about-and-updates).

### Building from source

You need a recent stable [Rust](https://rustup.rs) toolchain.

```sh
git clone --recurse-submodules https://github.com/Sandvoxel/bowshock
cd bowshock
cargo run --release -p bowshock
```

The motor and parts catalogues come from the `data/` submodule; in an existing checkout without it, run `git submodule update --init`.

## The first launch

The first time you start Bowshock, a welcome window asks for the basics: units (a named set, or **Custom** to pick a unit for each quantity), theme, how the Build view opens (2D or 3D, and Solid, Cutaway or X-ray), and whether to check for updates at start-up. Then start with the example rocket, a blank rocket or a file of your own. **Skip** (Esc) keeps the defaults. Everything it asks can be changed later in [Preferences](preferences.md).

## Your first five minutes

![The File menu with the examples expanded](images/examples-menu.png)

1. **Open an example.** **File > Examples** lists eight rockets, from a low-power Lark to a Mach 2 minimum-diameter rocket. **Cmd/Ctrl+E** opens the L1 certification rocket. The examples use most of what Bowshock can do, so they are a good place to look around.
2. **Look at the rocket.** The Build screen shows it side-on in 2D; **3D** in the view's toolbar lets you right-drag to orbit. Scroll to zoom. The CG (blue) and CP (red) markers and the stability margin in the status bar follow every change.
3. **Change something.** Click a part to select it. Drag a handle in the 3D view or type a number in the inspector on the right; both change the same dimension. Watch the margin move.
4. **Fly it.** Switch to **Simulate** and press **F5**. Each stored flight is flown and its apogee, speeds and landing appear on the right.
5. **Save.** **Cmd/Ctrl+S** saves a `.bowshock` file.

To start your own rocket, use **File > New** for a blank sheet and drag a body tube from the parts bin on the left; the inspector then offers its starting size and a motor tube in one click. [Building a rocket](building.md) explains the rest.

Settings such as units and theme belong to you, not to the rocket file: see [Preferences](preferences.md).
