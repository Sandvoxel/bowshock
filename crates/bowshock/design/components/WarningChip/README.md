# WarningChip

A compact, outlined status label: always icon + words + (where relevant) the number that's wrong and the limit it broke.

- 22 px tall, square, 1 px border in the state colour, text in the same colour, transparent fill so it sits on any surface.
- States: `ok`, `warn`, `err`, and neutral `info` (conditions, context).
- Messages follow "*what* · *by how much* (*limit*)": "Unstable · 0.31 cal (min 1.0)".
- **Issue chips** (the status strip's error and warning counts) list every issue on hover, so the strip never prints a cause as text. Clicking one selects the first cause that can be selected (the part, or the field), and the inspector scrolls to it.
