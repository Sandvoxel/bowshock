# Building a rocket

![The Build screen: parts bin, 3D view, Station Lanes and the inspector](images/build.png)

The Build screen has four areas:

| Area | Where | What it is for |
| --- | --- | --- |
| **Parts bin** | left | every part you can add, by category, with a search box |
| **3D view** | centre | the rocket itself; select parts and drag their handles |
| **Station Lanes** | the column beside the 3D view | every part lined up by its position along the rocket, grouped by system |
| **Inspector** | right | the numbers of the selected part, or of the whole rocket when nothing is selected |

**Tab** folds both side columns away for a full-screen view. The status bar along the bottom shows the active motor configuration, the mass and the stability margin at all times.

## Adding parts

The parts bin has seven categories, picked with the rail on its left edge (or the keys **1** to **7** while the pointer is over the bin). **/** searches all of them.

| Category | Holds |
| --- | --- |
| Airframe | nose cones, body tubes, transitions, boattails, payload bays, pods |
| Fins & guides | fin sets, launch lugs, rail buttons |
| Internal | inner tubes and motor mounts, centering rings, bulkheads, couplers, avionics bays |
| Recovery | parachutes, streamers, shock cord, ejection charges |
| Mass | altimeters, trackers, batteries, payload, ballast |
| Motors | motors that fit the selected mount |
| Presets | parts you saved for reuse (drag one onto the rocket, or click it) |

Drag a part onto the rocket and let go where it belongs. If you prefer, **Preferences > Editor > Click to place** lets you click a part, then click where it goes (**Esc** puts it back). While you hold a part, the bin turns into a drop zone: drop on it to delete the part, or on the shelf at its foot to save it as an [assembly](assemblies.md).

New parts take the rocket's diameter, so a tube dropped behind a nose fits it.

The first part you place on an empty rocket opens a **Starting size** card at the top of the inspector: click a stock diameter (BT-50, BT-60, BT-80, 3 in, 4 in, or the 38 mm and 54 mm motor sizes for a minimum-diameter build) or type your own, and the part takes that size with its proportions kept. For a body tube it also offers a motor tube: none, a size that fits, or minimum diameter. Parts you add next match the size. **Done**, or selecting anything else, closes the card; one **Undo** goes back to the size you dropped.

### Parking parts

To rearrange a stack without losing anything, drag a part off the rocket (or a new part, preset or saved assembly out of the bin) and let go in empty space: it is **parked** as a ghost exactly where you let go (nudged sideways only if it would overlap the rocket or another ghost), with everything it carries: its fins, rings and mount, and the settings you gave them (each configuration's motors and delays, recovery timing, notes, formulas inside the group). Parked sections take no part in the design (no mass, stability, flights or exports) but are saved with the file. Drag a ghost, or its bar in the **Parked** strip under Station Lanes, back onto the rocket to place it (let go in empty space instead and the ghost moves there), or click it and use **Unpark at end** or **Delete** in the inspector (**Delete** also works on the selected ghost). **Ctrl**-drag copies: a copy let go in empty space is parked and the original stays, and a **Ctrl**-dragged ghost carries a copy of itself. Drop a part on the parts bin to delete it instead; **Esc** puts a carried part, or ghost, back where it was.

## The 3D view

- **Right-drag** orbits, **middle-drag** pans, the **scroll wheel** zooms toward the pointer, **Alt + right-drag** rolls. On a trackpad, two-finger scrolling orbits, **Shift** pans and a pinch zooms.
- **F** frames the whole rocket. The cube in the corner turns the view to a side; its home button returns to the three-quarter view.
- The toolbar switches between **3D** and a flat **2D** profile, and between **Solid**, **Cutaway**, **X-ray** and **Exploded** (keys **1** to **4** over the view), so you can see and pick the parts inside the airframe.
- Click a part to select it. **Shift**-click or **Cmd/Ctrl**-click adds or removes parts from the selection. Double-click focuses on a part; **Esc** steps back out. Right-click opens the part menu: rename, duplicate, delete, symmetry, motor mount, scale.
- The selected part shows **handles**. Drag one to change that dimension. A plain drag snaps to the grid step in the toolbar, **Cmd/Ctrl** snaps to a coarser step, and **Shift** snaps to the nearest edge of another part.

## Station Lanes

Station Lanes shows every part as a bar at its real position along the rocket, nose at the top, with one lane per system: Structure, Aero, Propulsion, Recovery and Avionics. The CG and CP lines run across all of them.

- Drag a bar to move the part; drag its ends to resize it. Right-click a lane for **Add here…**.
- Click a system in the legend to hide it; **Shift**-click to show only that system.
- **L** collapses the lanes to just the ruler; **M** pins the mass shading.
- **View > Compare configurations in lanes** overlays the CG of every motor configuration.

Recovery joints that open in flight are drawn as dashed lines with a canopy symbol (see [Recovery](recovery.md)).

## The inspector

![The inspector showing a fin set: geometry, cross-section, fillet and tab](images/inspector-fins.png)

With nothing selected, the inspector shows the **rocket**: its name, designer, description and tags, its reference diameter and length, the stability limits it is judged against, and its health. With a part selected it shows that part in numbered sections: **Geometry**, **Position**, **Material & finish**, **Mass** and **Notes**, and for fins **Flutter**.

- Number fields take a value, a value with a unit (`3 in`, `76.2 mm`), or a short expression (`3*25.4`). Drag the grip on the left of a field to scrub it.
- Every edit is one undo step (**Cmd/Ctrl+Z**); a scrub counts as one.
- With several parts selected, the inspector edits the fields they share.

### Fins

Fin sets can be trapezoidal, elliptical or freeform; a freeform outline can be traced from a photo or drawing (**Outline from image…**). Each fin set has a **cross-section** (square, rounded, airfoil, double wedge, hexagonal), an optional **fillet** along the root, and optional **through-the-wall tabs**. The cross-section changes drag; fillets and tabs change mass and CG only. A new tab reaches down to the motor mount and runs along the longest stretch of the root that's clear of the centering rings. While a tab fills the gap Bowshock gave it, it keeps filling it: move a ring, the fins or the mount and the tab grows, shrinks or moves to match. A tab you size yourself stays as you set it, unless a ring is moved onto it; if you put it through a ring, **To mount** in the **Tab** section fits it between them again.

The **Flutter** section gathers everything that sets the fins' flutter margin in one place: the margin from the last flight, the thickness and height, the material, its shear modulus (which you can override), and whether the fins are laminated tip to tip.

Fins, lugs and rail buttons are groups of identical copies around the tube. The fin count edits the group; **Unlink for this fin** and **Detach** take one copy out, **Rejoin group** puts it back.

Rail buttons and launch lugs go on one at a time, whatever the symmetry count, and snap in line: the first one goes where you drop it, and every one you add or move after that lands at the same angle round the tube, so they all ride the rail. To put the line somewhere else, change a button's angle in the inspector.

### Materials

Every part has a material and a surface finish under **Material & finish**. Materials set the mass, and for fins the stiffness that the flutter check uses. The finish sets skin-friction drag.

## Health checks

Bowshock checks the rocket as you build and reports problems in the status bar (**errors** in red, **warnings** in amber) and in the rocket inspector's **Health** section. Click one to jump to the part it concerns. Typical checks:

- a stability margin outside the rocket's limits (shown in the inspector's **Stability limits**);
- fins that would flutter below the rocket's top speed;
- a parachute that is too small for a safe descent, or does not fit its tube;
- a motor that does not fit its mount, or a thrust-to-weight ratio too low to leave the rail safely;
- an ejection charge too weak to break its shear pins.

Each check can be switched off or given another threshold in **Preferences > Checks**, for all rockets or for this one only.

## Scaling and grouping

- **Scale rocket…** (in the rocket inspector's menu) or **Scale…** (part menu) scales everything by a factor or to a target length, as one undo step.
- **Edit > Group** (**Cmd/Ctrl+G**) turns the selection into a reusable [assembly](assemblies.md).
