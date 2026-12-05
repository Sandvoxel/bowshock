# PartsBin

Where parts come from. A narrow **category rail** (icons only) next to an **icon grid** of the parts in that category.

- **Rail** (`rail-w`, 44 px, icons starting at y 62): Airframe · Fins & guides · Internal · Recovery · Mass · Presets. The active category gets a 2 px `accent` inside edge. Hovering shows the name; the keys `1`–`6` switch category while the cursor is over the bin.
- **Tile grid**: three tiles per row, each the true side silhouette of the part over its name. Default size (`Ø76.2 × 600.0`) and, for an unavailable part, the reason ("Payload bay needs a coupler above it") are in the tooltip. Each nose shape has its own tile (Nose cone (ogive), Conical, Elliptical, Von Kármán, Parabolic); the Inspector can still change the shape of a placed nose.
- **Presets** stay ruled rows, because their names are what tells them apart. There is no Motors tab: motors are chosen in the configuration picker (status strip CONFIG, or the Inspector's Motor row on a motor mount).
- **Saved** is a collapsible one-line head. Its help text is not printed; the head's tooltip explains it.
- **Size to selection** is a small toggle with a tooltip, not a permanent checkbox line. Defaults follow the selected part's diameter, so a tube dropped onto a 76.2 mm rocket is already 76.2 mm.
- **Copies · Next part** (the radial count, 1 / 2 / 3 / 4 / 6 / 8) and angle snap (off / 15° / 45°) appear only on the Fins & guides tab, or while a radial part is carried. They apply to the next part placed; a placed part's own count is in the Inspector. `X` / `Shift+X` cycles the count, also mid-drag.
- **Hover** `bg-400`. **Dragging**: the grabbed tile is marked and the ghost goes into the viewport; the only drag hint is the one at the cursor (see ViewportOverlay). **Unavailable**: 45 % opacity, with the reason in the tooltip.
- **Every tile is drag-and-drop.** Drag it into the viewport to snap onto an attach node, or onto Station Lanes to drop it at an exact station. Radial parts arrive as a linked symmetry group.
- Click = attach aft of the selection (or at the best node). A dropped part is selected at once and numbered if its name is taken (`Body tube 2`). Double-click = attach and focus the first field in the inspector. With **Click to place** (Preferences > Editor) a click on a tile instead picks the part up and it stays in hand until a click puts it down.
- **Delete strip.** Only a part picked up off the rocket shows the delete target: a thin `err` strip at the bin's foot, `Drop to delete`. A bin part dragged over the bin shows no delete target and is discarded there. See ViewportOverlay.
- `/` focuses search. Search covers every category and the material and preset libraries.
- **Presets** holds user-saved assemblies (a whole fin can, a nose with its shoulder and bulkhead) and parts imported from vendor catalogues.

**iced:** a `row![rail, grid]` inside the left `pane_grid` pane. Each tile is a `mouse_area` that starts a drag on press-and-move (more than 4 px) and adds on click.
