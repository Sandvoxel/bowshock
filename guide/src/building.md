# Building a rocket

The **Build** screen has four panes: the parts bin (left), the 3D viewport, Station Lanes (an upright column beside the
viewport) and the inspector (right). **Tab** folds both side columns away for a full-screen viewport.

## The parts bin

The bin has seven categories, also reachable with the keys **1** to **7** while the pointer is over the bin:

| Category | Holds |
| --- | --- |
| Airframe | nose cones, body tubes, transitions, couplers |
| Fins & guides | fin sets, launch lugs, rail buttons |
| Internal | inner tubes, rings, bulkheads |
| Recovery | parachutes, streamers, shock cord |
| Mass | avionics, payload, ballast |
| Motors | motors from the catalogue |
| Presets | saved parts (JSON files in the presets folder) |

`/` focuses the search box. A "size to" option fits new parts to the tube they are going into. Drag a part onto the rocket
(or, with **Preferences > Editor > Click to place**, click a part and click again to put it down; Esc puts it back). While a
part is in hand the bin becomes a drop zone: over the bin it says `Drop to delete`, over the assemblies shelf at its foot
`Drop to save` ([Assemblies](assemblies.md)).

## The viewport

* **Right-drag** orbits, **middle-drag** pans, **Alt + right-drag** rolls, the wheel zooms about the cursor. On a trackpad,
  two-finger scroll orbits (**Shift** pans, **Cmd/Ctrl** zooms) and a pinch zooms.
* **F** (pointer over the viewport) or a middle double-click fits the rocket. The toolbar switches **3D** and **2D** (profile)
  views and **Solid / Cutaway / X-ray / Exploded** (keys **1** to **4**) so internal parts can be seen and picked.
  **Esc** leaves a focused part or the exploded view.
* Click a part to select it, **Shift** or **Cmd/Ctrl**-click to add or remove one from the selection, double-click to focus on it.
  Right-click opens the part menu (rename, duplicate, delete, symmetry, detach, motor mount, focus, scale).
* Handles on the selected part edit its dimensions. A plain drag snaps to a grid step, **Ctrl/Cmd** to a coarse step, and **Shift**
  catches the nearest target (for example a coupler straddling a tube end). **Alt** shows every handle of a part.
* The CG (blue) and CP (red) markers can be hidden from the **View** menu.

## Station Lanes

Station Lanes lines every part up with the model by station, upright like the rocket with the nose at the top. There is one lane per
**system** (Structure, Aero, Propulsion, Recovery, Avionics), a name column, a ruler, and the CG and CP running through all of them.
Parts are bars at their real position: drag a bar to move it, drag its ends to resize, and use the right-click "Add here..." menu
to add a part at a station. Opened recovery joints appear as dashed lines with a canopy glyph ([Recovery](recovery.md)).

The legend filters the lanes: click a system to hide or show it, Shift-click to show only it. **L** collapses the lanes to the
ruler and **M** pins the mass shading. **View > Compare configurations in lanes** overlays the CG of every motor configuration.
The lanes always fit the whole rocket; they do not follow the viewport camera.

## The inspector

With nothing selected the inspector is the **Rocket** inspector: name, designer, length, stages, configurations, ballast, the
balance (mass, CG, CP, margin) and the stability band limits. With a part selected it shows numbered sections: 01 Geometry,
02 Position, 03 Material & finish, 04 Mass, 05 Notes. Fields take a number, a number with a unit, or an expression; they scrub by
dragging, and each edit is one undo step (consecutive scrubs merge). Health chips beside the numbers warn about fin flutter,
parachute descent rate, a recovery device that does not fit its tube and a motor that does not fit its mount.

Also worth knowing:

* **Symmetry.** Fin sets, lugs and other radial parts are a group of N copies; the symmetry bar edits the group, *Unlink for this
  fin* and *Detach* take a copy out, *Rejoin group* brings a part back. **X** cycles the bin's symmetry setting.
* **Fins.** Fin sets (trapezoidal), elliptical fins and free-form fins; a free-form fin outline can be traced from a PNG or JPEG
  photo or drawing. Through-the-wall tabs and **fin fillets** (an epoxy bead along both sides of each fin root, curved or chamfered,
  with a radius) change a fin's mass and CG; they do not change the aerodynamics.
* **Couplers and internal parts** sit inside tubes. A coupler running through a joint holds it closed for recovery.
* **Multi-select.** With several parts selected the inspector edits the fields they share.
* **Scale.** *Scale rocket...* in the rocket inspector (or *Scale...* in the part menu) multiplies everything by one factor, or to a
  target length, as one undo step.
* **Edit > Group** turns the selection into an [assembly](assemblies.md).

## Motors, configurations and stages

A **configuration** is a motor choice for every motor mount. **Ctrl/Cmd+L** (or the top bar's configuration menu) opens the
motor picker, a table of every motor with the stability margin the rocket would have with it; motors that do not fit the mount
stay listed, faint, with the reason. The sources are the bundled ThrustCurve.org catalogue, your own `.eng` files and motors
downloaded earlier, plus a live ThrustCurve.org search (which needs a network connection). A downloaded curve is cached for offline
use. When a document uses a motor the database lacks, the windowed app tries to fetch it on load.

Stages are derived from the motor mounts. Select a separation marker to edit when the stage separates and when the next one
lights, per configuration.

## Warnings

The status strip shows mass, CG, CP and the stability margin in calibers for the current configuration. A margin outside its band,
thrust-to-weight under the minimum, a recovery device that deploys on ejection with no ejection charge, a fin tab that does not
reach and similar issues are listed as warnings and tied to the part they concern.
