# StatusStrip

The bottom bar, always visible: the rocket's vital numbers update live as you build. Three values, one home each.

- Height `statusbar-h` (36 px), `bg-100`, `line-100` top border. Readouts are key (`ink-faint`) + value (mono `ink`), in ruled cells like an instrument panel; keys are uppercase mono.
- Cells, in fixed order: **Config · Mass · Stability**. On a staged rocket a **Phase** switch follows Config. Nothing else: no length, no reference diameter, no CG or CP cells, no "Selected" cell.
- **Config** (`CONFIG H128W ▴`) opens the configuration menu (see **ConfigPicker**). Empty rocket: the Config cell only.
- **Stability** shows a compact gauge (bands + tick) and the margin in calibers, with unit. Its numbers for CG and CP show on hover of the cell; CG and CP themselves are markers on the rocket and in the lanes.
- **Issue chips** on the right: one error chip and one warning chip, counted from the physics issues. Hovering lists every issue; clicking selects the first cause (see **WarningChip**). Error text is red, warning text amber, and nothing is printed in green for a failure. An empty rocket shows no chip until the user has added a part.
- A transient message (undo, redo) appears at the right and clears itself after a few seconds.
- While dragging, values that are changing use `ink` at weight 600 so the eye can track them. The drag readout itself lives in the lane badge, not here.
