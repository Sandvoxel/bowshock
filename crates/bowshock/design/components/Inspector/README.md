# Inspector

The right-hand column that edits whatever is selected. It's the exact, typed counterpart to dragging in the viewport.

- Width `right-panel-w` (304 px, resizable 260–440). `bg-200`.
- **Header** (44 px): part silhouette, part name, a **sub-type select** where the part has one (Trapezoidal / Elliptical / Freeform, which swaps the geometry fields), and an overflow menu. The name is read-only here: the top bar's title is the one place to rename.
- **Overflow menu** holds the actions that act on the whole part: *Detach*, *Split all* and the like. A linked group's state (`LINKED ×3`) is a single chip in the header, shown once.
- **Accordion, one section open at a time.** Each section is a numbered uppercase mono head (`01 GEOMETRY`). A closed section is one row: chevron, number and name, and a one-line summary of its values at the right. The open section's fields show below its row. The open section is remembered per part type, so selecting another part of the same type comes back as it was left.
  1. **Geometry**: the part's own shape. Open by default.
  2. **Position**: *Relative to* (Top / Middle / Bottom of parent, or After previous) + offset, then cant and rotation where they apply.
  3. **Material & finish**: material from the database (its density in a short label) and surface finish. Citations are in a tooltip.
  4. **Mass**: the computed value, with an *Override…* action that turns it into a `UnitInput` in the override state. Mass is shown once per part: the status strip does not repeat it.
  5. **Notes** (collapsed by default).
- **Advanced disclosures.** Rarely used fields sit behind a quiet `▸` disclosure row inside their section: a fin's Fillet and Tab, a boattail's Shoulders, a motor mount's Motor and ejection. Any number of disclosures can be open.
- **Empty states.** Not a shell of zeros: an empty rocket shows only Name and Designer. A rocket with parts shows **Rocket** with Name, Designer and a collapsed **Stability limits** section. Stages, Configuration and Balance are not shown here (the status strip, lanes and the configuration menu carry them).
- **One delay row.** A motor mount's delay appears once, with one fix action (for example *Use 8.00 s*), not as three rows.
- Derived values (sweep angle from sweep length and chord, a nose's computed inner diameter) show as `auto` fields, and a derived quantity appears once. Typing into one flips which of the pair is driven.
- Warnings about a field appear as an inline note under that field. Health checks specific to the part (fin flutter, a chute packing in its tube) use an inline chip at the end of their section.
- **Multi-select** shows only the fields the selected parts share. Mixed values display as `—` and typing sets all of them.
- Nothing is selected → the inspector shows the **Rocket** view above.

**iced:** `scrollable(column![header, accordion(...)])`. Sections use the `widgets::accordion` state (keyed by part type) and the `widgets::disclosure::advanced` row.
