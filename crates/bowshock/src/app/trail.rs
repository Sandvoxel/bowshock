//! The action trail: one log line per thing the person did, so a bug report's log can be followed step by step.

/// Messages that fire continuously (pointer motion, hover, animation, layout): never a step to repeat.
const NOISE: &[&str] = &[
    "Hover",
    "Hovered",
    "HoverPart",
    "RowHover",
    "ShelfHover",
    "TileEnter",
    "TileLeave",
    "LibraryTileEnter",
    "LibraryTileLeave",
    "CursorMoved",
    "Cursor",
    "Tick",
    "CgTick",
    "Frame",
    "Pan",
    "Panning",
    "Nav",
    "PreviewNav",
    "Wheel",
    "Scrolled",
    "Modifiers",
    "Resized",
    "Sized",
    "Layout",
    "PlotLayout",
    "Nothing",
    "Ignore",
    "Released",
];

/// Longest line logged; message payloads past it are cut.
const MAX_LINE: usize = 240;
/// Leading characters that identify an action for collapsing repeats (the variant path, not its values).
const KEY_LEN: usize = 48;

/// The last logged action and how many times it repeated since.
#[derive(Default)]
pub struct Trail {
    key: String,
    repeats: u32,
}

impl Trail {
    /// Logs `debug` (a message's `{:?}`) unless it is noise or repeats the previous action, which is counted instead.
    pub fn record(&mut self, debug: &str) {
        if is_noise(debug) {
            return;
        }
        let key: String = debug.chars().take(KEY_LEN).collect();
        if key == self.key {
            self.repeats += 1;
            return;
        }
        if self.repeats > 0 {
            log::info!(target: "bowshock::action", "(previous action ×{} more)", self.repeats);
        }
        self.key = key;
        self.repeats = 0;
        match debug.char_indices().nth(MAX_LINE) {
            Some((cut, _)) => log::info!(target: "bowshock::action", "{}…", &debug[..cut]),
            None => log::info!(target: "bowshock::action", "{debug}"),
        }
    }
}

/// Whether any variant name in `debug` is one of [`NOISE`]: a name is a run of identifier characters followed by `(`, `{`, `,`, `)` or the end.
fn is_noise(debug: &str) -> bool {
    let bytes = debug.as_bytes();
    let mut start = None;
    for (i, &b) in bytes.iter().enumerate().chain(std::iter::once((bytes.len(), &b' '))) {
        let ident = b.is_ascii_alphanumeric() || b == b'_';
        match (start, ident) {
            (None, true) => start = Some(i),
            (Some(s), false) => {
                if matches!(b, b'(' | b'{' | b',' | b')' | b' ') && NOISE.contains(&&debug[s..i]) {
                    return true;
                }
                start = None;
            }
            _ => {}
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pointer_noise_is_dropped_but_actions_named_alike_are_kept() {
        assert!(is_noise("Build(Viewport(CursorMoved(Point { x: 1.0, y: 2.0 })))"));
        assert!(is_noise("Simulate(Tick)"));
        assert!(!is_noise("Build(Inspector(MoveUp(PartId(3))))"), "a reorder is an action");
        assert!(!is_noise("Build(Inspector(RootChord(\"0.15\")))"));
    }
}
