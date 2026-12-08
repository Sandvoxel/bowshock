# Import and export

## File formats

| Extension | What it is |
| --- | --- |
| `.bowshock` | a rocket document: parts, materials, configurations, recovery plan, stored flights, plot layouts, stored CFD tables. Binary: the `BOWSHOCK` magic, a version number, then deflated CBOR |
| `.bowasm` | one assembly (a bay, a stage, a fin set) in the assemblies library: [Assemblies and the library](assemblies.md) |
| `.ork` | an OpenRocket design, read only (import) |

## Importing an OpenRocket design

**File > Import OpenRocket (.ork)...**, `bowshock design.ork`, or opening an `.ork` with **File > Open** loads the design as a
new unsaved rocket. From a terminal, `bowshock import <file.ork> <out.bowshock>` converts it without opening the app.

The importer reads the ZIP, bare XML and gzip forms of `.ork`. Stages are concatenated into one stack (the document derives its
stages from the motor mounts); stage separation and ignition events become configuration events; recovery gear, avionics bays and
mass components are placed where OpenRocket puts them. **Everything the document model cannot express becomes a warning**, listed
when the design is imported (on stderr for `bowshock import`), so nothing is dropped silently. The command-line form also lists the
motors the design uses and whether each is in the bundled database or in your motors folder. Thrust curves stored in the file are
registered before the ThrustCurve.org lookup, so they are never fetched.

The measured differences between Bowshock and OpenRocket on the same designs are in
[docs/openrocket-comparison.md](https://github.com/Sandvoxel/bowshock/blob/main/docs/openrocket-comparison.md).

## Importing assemblies

**File > Import assemblies...** adds `.bowasm` files to the library.

## Exports

| Menu item | Writes |
| --- | --- |
| **Export 3D model...** | OBJ or binary STL of the rocket (millimetres), with an option to include the internal parts |
| **Export image...** | a PNG render of the viewport at 1920x1080, 2560x1440, 3840x2160 or a custom size, optionally with a transparent background |
| **Print / export PDF...** (**Ctrl/Cmd+P**) | a PDF: the parts list and design report (side view with CG and CP, the summary and configuration tables, the flights, the health warnings) and the full-size templates |
| Analyze: **CSV** | the computed curves of the current analysis |
| Analyze: **RASAero .CDX1** | the airframe as a RASAero II project file (inches): nose cone, tubes, transitions, boattail, fins, rail guides and launch lugs, the finish, and each stage below the top one as a booster (up to two). Geometry RASAero II cannot hold (pods, tube fins, a third booster...) or that is approximated (elliptical and freeform fins, the finish's roughness) is counted in the status line and listed in the file's *Options > Comments* |
| Analyze: **OpenRocket CFD** | with CFD on and a table solved: aerodynamic lookup tables (drag `Mach,AoA,Cd`, stability `Mach,AoA,Cn,Cm,Cp`) for OpenRocket's *Aerodynamic data* option |

The templates are fin outlines, centering rings and bulkheads, flat patterns of cones and transitions, and a strip that marks where
the fins go around a tube. They are drawn at 1:1; a drawing larger than a page is tiled with a 10 mm overlap, and every page carries
a 25 mm and a 1 in square so the print can be checked with a ruler (print at 100 %, no scaling). The PDF is built on a worker
thread because the report flies every flight of the document fresh.

The **RASAero .CDX1** file holds the airframe only: choose the motors, the weights and the launch site in RASAero II (a booster needs fins
there, so a finless booster is written with a vanishingly small set, and the file says so). RASAero II and OpenRocket CSV files can
be loaded the other way, as comparison overlays ([Analysis](analyzing.md#comparing)); how the numbers compare is in
[docs/rasaero-comparison.md](https://github.com/Sandvoxel/bowshock/blob/main/docs/rasaero-comparison.md).

## Where your data lives

Per-user files are under `~/.config/bowshock/` (the app reads `$HOME`):

| Path | Holds | Override |
| --- | --- | --- |
| `settings.json` | [Preferences](preferences.md) | `BOWSHOCK_SETTINGS_FILE` |
| `recent.txt` | the recent-files list | `BOWSHOCK_RECENT_FILE` |
| `motors/` | motors downloaded from ThrustCurve.org, and any `.eng` files you put there | `BOWSHOCK_MOTORS_DIR` |
| `assemblies/` | the assemblies library | `BOWSHOCK_ASSEMBLIES_DIR` |
| `presets/` | your part presets | `BOWSHOCK_PRESETS_DIR` |

`BOWSHOCK_THRUSTCURVE_API` points the ThrustCurve.org client at another endpoint. A headless `bowshock drive` run keeps no
settings and no assemblies library unless the matching variable names one, so scripts see the same defaults on every machine.
**Preferences > Storage** shows these places and their sizes.

The app works offline except for the ThrustCurve.org motor search and downloads, the Open-Meteo wind forecast, and (with CFD) remote
compute over SSH.
