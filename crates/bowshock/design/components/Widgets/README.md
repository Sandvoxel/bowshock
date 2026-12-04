# Widgets

The shared pieces the revamped screens are built from (`crates/bowshock/src/widgets/`). They replace the permanent text, repeated labels and dense stacks of the first design. Each one has one look and one behaviour, so a screen that uses it does not invent its own.

- **Accordion** (`accordion.rs`): numbered sections of which one is open at a time. A closed section is one row (chevron, `02 POSITION`, a one-line summary of its values at the right). The open section shows its fields below the row. The open section is remembered per key (a part type, an analysis). Used by the Inspector, the results panel and the Analyze panel.
- **Hover tip** (`tip.rs`): one look for every surface: `bg-200` in a 1 px `line-200` frame, 13 px text, mono numbers. Canvas surfaces (Station Lanes, plots, the viewport overlays, the ground track) place it beside the anchor, flipped where it would run out and clamped inside their bounds. Ordinary widgets use the same look through the window tooltip.
- **Disclosure row** (`disclosure.rs`): a quiet `▸ Advanced` line that expands rarely used fields in place (a fin's Fillet and Tab, a boattail's Shoulders, a motor mount's Motor and ejection). It has no number and no summary; any number can be open.
- **Empty state** (`empty.rs`): one message in the middle of the space with nothing to show, and at most one action (`Go to Build`). It replaces panels of zeros, dash cells and repeated "cannot…" lines.
- **Info popover** (`info.rs`): a small `i` mark that opens a short paragraph beside it. It replaces help text that sat permanently in the layout. One popover is open at a time.
- **Issue chip** (`issue_chip.rs`): the count of problems as one chip. Hovering lists every issue; pressing selects the first cause that can be selected (a part, or a field). The status strip builds one chip per severity. See **WarningChip**.

Rules that apply to all of them:
- Colours, sizes and type come from `tokens`; no widget brings its own.
- Hover text explains; it never carries a value that is also printed on screen.
- Square corners, no shadows.
