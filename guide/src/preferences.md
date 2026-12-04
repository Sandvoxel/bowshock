# Preferences

**Edit > Preferences...** (**Ctrl/Cmd+,**, or the top bar's Preferences button) opens one window with a list of sections. Every
control applies at once and is kept for you, not in the document (in `~/.config/bowshock/settings.json`,
[Import and export](import-export.md#where-your-data-lives)). Esc closes it.

| Section | What it sets |
| --- | --- |
| **Appearance** | the theme, Dark or Light, and whether the Simulate map and 3D replay show [satellite imagery](simulating.md#reading-a-result) of the launch site and its flights land on its terrain |
| **Editor** | how parts are placed from the parts bin: **Drag and drop**, or **Click to place** (click a part, then click where it goes) |
| **Units** | the display unit set: a preset (mm / g / s is the default; also cm / g / s, m / kg / s, in / oz / s and ft / lb / s) or a custom choice per kind of quantity (lengths, masses, velocities, ...). Documents are always stored in SI; only the display changes |
| **Storage** | where the settings, the downloaded motors and the caches live, how big each is, **Open folder** for each, and **Clear** for the caches (the downloaded motors, the satellite imagery and, with CFD, the GPU kernel cache). Clearing a cache never touches your rockets or settings |
| **Compute** | (build with `--features cfd`, listed while CFD is on) which machines run CFD solves: [CFD](cfd.md) |
| **Experimental** | (build with `--features cfd`) the CFD switch |
