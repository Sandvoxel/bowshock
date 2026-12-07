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
| Motors | motors that fit the selected mount, ranked by the search; the chooser's button opens every filter, size and curve |
| Presets | saved parts (JSON files in the presets folder) |

`/` focuses the search box. A "size to" option fits new parts to the tube they are going into. Drag a part onto the rocket
(or, with **Preferences > Editor > Click to place**, click a part and click again to put it down; Esc puts it back). While a
part is in hand the bin becomes a drop zone: over the bin it says `Drop to delete`, over the assemblies shelf at its foot
`Drop to save` ([Assemblies](assemblies.md)).

A **Bulkhead / ring** is one tile: a bulkhead, a centering ring where an inner tube passes through it, and the stepped closure of a
coupler's end. Dropped (or clicked, with the motor mount selected) on the fore end of a motor mount, its aft face against the tube, it is a
**cup**, one piece: a solid top as wide as the body tube's bore, with sides that fill the gap in to the mount's outer diameter, one
mount diameter deep unless you set the **Cup** depth. The motor tube slides into the pocket. An eyebolt or U-bolt on a cup is on the axis
of its fore face and its shaft and nut reach into the mount, so the motor-fit check counts the mount that much shorter. Set **Cup** to
Plain to keep an ordinary disc there.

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

A **configuration** is a motor choice for every motor mount. **Ctrl/Cmd+L** (or *New configuration…* in the top bar's configuration
menu) opens the **motor chooser**, one large window for picking motors; *Edit* on a configuration, or the Motors tab's *Open motor
chooser…* button, opens it on an existing configuration to change its motors, delays and name in place.

The chooser has three regions.

* **Filters** (left): a search box, the impulse classes as one A to O range (click a class, click a second to extend the range), *Fits mount*
  or *Any size*, maker, type (single-use, reload, hybrid), adjustable delay and *Show discontinued* (off: motors ThrustCurve.org lists as
  out of production are hidden, and the table says how many). The search is loose: `h128`, `at j`, `cti 38`, `estes c6` all work.
* **Results** (middle): the motors that fit the mount, best match of the search first. Click a column head to sort by it and again to
  reverse it. Each row shows the designation with its maker (and *discontinued*, *your file* or *downloaded* when that applies), the
  class and total impulse, average thrust, burn time and delays, and then how **this rocket** flies with the motor: apogee, rail-exit
  speed and the static margin off the rail. These are flown in the background (a quick, summary-fidelity flight of the rocket as it is,
  in the conditions of the selected Simulate flight), rows on screen first, so typing and scrolling never wait; a small spinner shows
  a number that is on its way. A rail exit under 15 m/s or a margin outside the document's stability bands gets a chip. Motors that do
  not fit the mount (shown with *Any size*) are dimmed with the reason. With nothing typed, the motors you used lately come first.
* **Detail** (right): the highlighted motor's thrust curve, what the rocket does with it, its ejection delay and its specs. For a motor
  with an adjustable delay the delay section works like the inspector's: the delay it ships with, how much is drilled off (stepper), the
  time it fires at, the optimum delay from the quick flight (burnout to apogee) with a chip for how far off the setting is, and an
  *Apply* button for the cut that gets closest; for a fixed-delay motor it lists the delays it comes with and offers the nearest to the
  optimum. *Plugged* removes the ejection charge. **Pin** (or **P**) keeps up to three motors for comparison: their curves overlay and
  their numbers, quick flights included, read side by side.

The ThrustCurve.org search is part of the same table. When the text finds only a few motors here, the table offers *Search
ThrustCurve.org for “…”*; its results appear under the local ones, and picking one downloads its curve (a worker thread; the curve is
cached for offline use) and selects it. Offline the row says so and everything local keeps working. *Load .eng / .rse…* in the footer adds
motor files of your own. When a document uses a motor the database lacks, the windowed app tries to fetch it on load.

A staged rocket gets one tab per stage at the top of the window, each showing the motor it holds; the quick flights of a stage's
candidates fly with the picks of the other stages. In the footer, a new configuration takes an optional name and **Use motor**; an
edited one has **Apply** (in place, keeping its id, name, staging, recovery timing and ballast), **Save as copy** and the name field.
Keys: type to search, **↑ ↓** (also PgUp, PgDn, Home, End) move the highlighted motor, **Enter** or a double click uses it, **P** pins,
**Esc** cancels.

Stages are derived from the motor mounts. Select a separation marker to edit when the stage separates and when the next one
lights, per configuration.

## Warnings

The status strip shows mass, CG, CP and the stability margin in calibers for the current configuration. A margin outside its band,
thrust-to-weight under the minimum, a recovery device that deploys on ejection with no ejection charge, a fin tab that does not
reach and similar issues are listed as warnings and tied to the part they concern.
