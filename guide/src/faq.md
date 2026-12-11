# FAQ

## What does PRE-ALPHA mean?

Bowshock is early software. Its predictions are checked against measured data ([Accuracy](accuracy.md)) but not validated for flight
safety. Check the stability margin and the apogee with another tool or by hand before you fly.

## How do I update?

When a newer version is out, an **UPDATE** chip appears in the top bar. Click it, then **Download** to open the release page, and
install the new version over the old one. Your settings, library and rockets are kept. **Preferences > About > Check now** checks
at any time.

## How do I report a bug?

**Preferences > About > Report a bug** opens a GitHub issue with your version and system filled in. Say what happened and what you
expected, and attach the `.bowshock` file if you can.

## macOS says Bowshock "cannot be opened"

The installers are not signed yet. Right-click Bowshock in Applications, choose **Open**, then **Open** again. You only need to do
this once.

## Windows says it "protected your PC"

Click **More info**, then **Run anyway**. This is because the installer is not signed yet.

## Bowshock closed and I had not saved

Start it again: your unsaved rocket comes back as it was, with its undo history.

## A flight result looks faint

The rocket or the flight's conditions changed since it was flown. Press **F5** to fly it again.

## A motor in my design is not found

Bowshock looks up missing motors on ThrustCurve.org when a rocket opens. Offline, or for a motor ThrustCurve.org does not list, put
its `.eng` or `.rse` file in the `motors` folder (see [Files](files.md#where-bowshock-keeps-things)) or use **Load .eng / .rse…** in
the motor chooser.

## Where are my settings and assemblies?

In `~/.config/bowshock/`. **Preferences > Storage** opens each folder. See [Files](files.md#where-bowshock-keeps-things).

## The CFD controls are missing

CFD is experimental and not in the installers. See [CFD](cfd.md).
