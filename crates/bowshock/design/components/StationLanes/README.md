# StationLanes

Where everything sits in the rocket. Every part is a bar **along the rocket's length**, at its real position measured from the nose tip ("station" is the aerospace word for that distance), with **one lane per system**, drawn **upright**: the nose at the top, stations running down, one lane per column. It replaces a component tree.

**Nothing is labelled at rest.** No legend, no leader labels, no system filter. Hovering a bar names the part, its station and its length; hovering the CG, the CP or the margin shows its number. The selection's name stands in a strip above the nose. Names only, no values, until the user points at something. A rocket with no parts shows a blank panel.

**Lanes are preset, one per system, in a fixed order.** A part's lane is decided by what it does, so every part has exactly one obvious home:

| Lane | Colour | What goes in it |
|---|---|---|
| **Structure** | `part-body` | Nose cone, body tubes, transitions, couplers, bulkheads, centering rings |
| **Aero** | `sys-aero` | Fins, rail buttons, launch lugs |
| **Propulsion** | `sys-propulsion` | Motor mount tube, motor, engine block, thrust ring, retainer |
| **Recovery** | `sys-recovery` | Parachutes, drogue, shock cord, harness, deployment charges |
| **Avionics & payload** | `sys-avionics` | Altimeters, batteries, trackers, payload, ballast |

The same colour marks a system everywhere: the lane's dot, its bars' edges, and that system's parts in **Cutaway** and **X-ray** (see InsideViews). Turn on cutaway and the magenta motor in 3D is the magenta bar in Propulsion.

**Lanes manage themselves**
- **Sub-rows appear automatically** when parts in one lane overlap (here the motor sits inside the mount, so Propulsion is two rows high), and disappear when they stop overlapping.
- **Empty lanes hide.** A minimum-diameter rocket with no avionics just doesn't show that lane.
- **Pods group.** The parts of one pod form a single `Pod ×N` bracket, with one tag, instead of a label per part.
- **No user-defined lanes.** That would turn the view into organising work.

**Balance**
- **CG and CP are dotted lines** through every lane (`cg` blue, `cp` red), so they read as markers and not as parts. In the foot strip they are small markers only. Their numbers show on hover.
- **Margin.** The margin is not printed in the lanes. It is in the status strip's Stability cell, and on hover of the CG/CP markers here.
- **Mass shading** is hidden at rest. While a part is being dragged, while the cursor is on the CG marker, or when pinned with `M`, a faint bar chart of mass per 50 mm draws behind the ruler ticks, so you can see which lump is pulling the CG. It reshapes live during a drag.

**Adding parts**
1. **Drag from the Parts bin onto any lane.** A dashed `accent` ghost bar follows the cursor, an `accent` tag on the ruler shows the exact station (`905.0`), and holding `Shift` snaps it to neighbouring parts' faces (see Snapping). A part dropped on the wrong lane goes to its own lane and the ghost jumps there, so you can't misfile anything.
2. **Right-click empty space in a lane → Add here…** opens a menu of only that system's parts, with the station prefilled.
3. **Anything added in the 3D view appears here automatically.** It's one model with two views.

**Editing**
- Click a bar = select (the same selection as the viewport and inspector), shown with `accent` corner brackets, never a fill. The selected part's name appears above the nose.
- **Drag a bar** sideways to move the part. **Drag an end** to change its length. CG/CP and the margin move live. The drag shows one readout, in the lane badge at the cursor; the viewport and the inspector hold their values until release.
- **The drag tag gives two distances**: from the tip, and from the nearest face of the part it sits in or snaps to (`400.0 from tip · 171.4 from tube front`). Fins read `from aft`.
- **Dragging an internal part shows its container** as two dashed walls at the ends of the tube it lives in. The drag stops at those walls.
- **Very short parts** (rings, bulkheads, rail buttons, charges) are drawn as small blocks at least 6 px wide, wider than true scale so they can be seen and grabbed. Hovering one names it and gives its station. Symmetry groups are one bar with a link glyph (`Fins ×3`).
- Overlap that's physical (a chute inside a tube) is normal. Overlap that isn't (two rings at one station) gets a `warn` dot.
- Wheel = zoom along the length, MMB = pan. When the 3D camera is side-on, the lanes lock to the viewport's scale, so parts sit directly under the model. `L` collapses everything to the 24 px ruler.

**Configurations**
- The motor bar in Propulsion is the motor of the current configuration (see **ConfigPicker**). Clicking it opens the configuration menu.
- With **Compare all in lanes** on (a check mark in the configuration menu), the other configurations' motors are dashed outlines in the same sub-row, and each one's CG is a small `cg` tick in the foot strip. Hovering a tick names its configuration.

**Stages**
- A rocket with motor mounts in line is staged, and the split is found from the mounts (see **Staging**). A dashed separation line runs through every lane at that joint, and the ruler names the stage on each side. The line can be selected but not dragged. Stages are numbered in firing order, so the booster is Stage 1.
- The ruler keeps running from the tip through the whole stack. Each stage has its own motor in Propulsion.
- The **Phase** switch in the status strip (beside Config, on staged rockets) chooses what flies: the full stack, or an upper stage alone. Parts that have dropped away fade to 30 % and CG, CP and the margin recompute for what's left.
- Dragging a part across the separation line moves it to the other stage. Moving a motor mount or the joint moves the line.

**iced:** a `canvas::Program`, upright in the panel (`pen` maps lane space to the screen). Each component's `(start, end, system)` gives a bar. Sub-rows come from greedy interval packing per lane, hit-testing is done on the CPU, and drags emit `MoveAxial(id, Δ)` / `Resize(id, end, Δ)`. Hover tips use `widgets::tip`, which keeps them inside the panel.
