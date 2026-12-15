//! Reusable UI widgets of the Bowshock kit (design/components). Screens compose these; none of them knows about the
//! rocket model.

pub mod accordion;
pub mod button;
pub mod chip;
pub mod dashed;
pub mod disclosure;
pub mod empty;
pub mod field;
mod forward;
pub mod gauge;
pub mod glyph;
pub mod ground_track;
pub mod icons;
pub mod info;
pub mod issue_chip;
pub mod marks;
pub mod modal;
pub mod modal_scope;
pub mod pinch;
pub mod plot;
pub mod press_outside;
pub mod segmented;
pub mod spinner;
pub mod stale;
pub mod status;
pub mod target;
pub mod tip;
pub mod unit_input;
pub mod window_frame;

/// A headless simulator of `element` at `size`, for tests. Each one creates a Vulkan instance, and the Vulkan loader crashes when two
/// threads do that at once (`loader_icd_scan`, under `cargo test`'s parallel threads), so construction takes turns.
#[cfg(test)]
pub(crate) fn simulator<'a, M: 'a>(size: iced::Size, element: iced::Element<'a, M>) -> iced_test::Simulator<'a, M> {
    static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _turn = TURN.lock().unwrap_or_else(|p| p.into_inner());
    iced_test::Simulator::with_size(iced::Settings::default(), size, element)
}
