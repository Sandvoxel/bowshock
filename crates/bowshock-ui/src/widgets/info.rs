//! Info popover: a small `i` mark that opens a short paragraph beside it. It replaces help text that sat permanently in the
//! layout; the paragraph appears on click and closes on a second click on the mark or a click anywhere else.
//!
//! Which popover is open is screen state, because iced draws a popover from the view. One [`Infos`] per screen serves every
//! mark on it (only one is open at a time):
//!
//! ```ignore
//! // state: infos: Infos       message: Info(info::Message) -> self.infos.update(m)
//! self.infos.view("flutter_method", "Martin's NACA TN 4197 method, clamped root.", Message::Info)
//! ```

use std::borrow::Cow;

use iced::widget::{button, container, popover, text};
use iced::{Element, Theme, Widget};

use super::glyph::{self, Mark, Tone};
use crate::theme;
use crate::tokens::{SPACE_1, SPACE_2, SPACE_3, TEXT_BODY};

/// Width of the paragraph box; longer text wraps.
pub const WIDTH: f32 = 280.0;

/// What a press on an info mark or outside its popover means.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Message {
    /// The mark `key` was pressed: open its paragraph, or close it if it was open.
    Toggle(&'static str),
    /// A press landed outside the open paragraph.
    Close,
}

/// Which info popover is open. Plain state: keep one in the screen and route [`Message`] to [`Infos::update`].
#[derive(Debug, Clone, Default)]
pub struct Infos {
    open: Option<&'static str>,
}

impl Infos {
    /// Applies a press.
    pub fn update(&mut self, message: Message) {
        match message {
            Message::Toggle(key) => self.open = if self.open == Some(key) { None } else { Some(key) },
            Message::Close => self.open = None,
        }
    }

    /// Whether the popover `key` is open.
    pub fn is_open(&self, key: &'static str) -> bool {
        self.open == Some(key)
    }

    /// The mark for `key`, with `paragraph` as its popover; `wrap` lifts [`Message`] into the screen's message.
    pub fn view<'a, M: Clone + 'a>(&self, key: &'static str, paragraph: impl Into<Cow<'a, str>>, wrap: impl Fn(Message) -> M) -> Element<'a, M> {
        info(self.is_open(key), paragraph, wrap(Message::Toggle(key)), wrap(Message::Close))
    }
}

/// The lowest-level form: an info mark that is `open` or not, publishing `on_toggle` when pressed and `on_close` when a press
/// lands outside the open paragraph. Prefer [`Infos::view`].
pub fn info<'a, M: Clone + 'a>(open: bool, paragraph: impl Into<Cow<'a, str>>, on_toggle: M, on_close: M) -> Element<'a, M> {
    let mark = glyph::icon(Mark::Info, if open { Tone::Ink } else { Tone::Faint }, 14.0);
    let trigger = button(mark).on_press(on_toggle).padding(SPACE_1 / 2.0).style(|t: &Theme, s| theme::ghost(t, s));
    let paragraph = paragraph.into();
    let popup = open.then(move || {
        container(text(paragraph).size(TEXT_BODY).style(theme::ink)).width(WIDTH).padding([SPACE_2, SPACE_3]).style(|t: &Theme| theme::tooltip(t))
    });
    popover(trigger, popup).position(popover::Position::Bottom).gap(SPACE_1).on_close(on_close).boxed()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_press_on_the_mark_closes_it_and_another_mark_takes_over() {
        let mut i = Infos::default();
        i.update(Message::Toggle("a"));
        assert!(i.is_open("a"));
        i.update(Message::Toggle("b"));
        assert!(i.is_open("b") && !i.is_open("a"));
        i.update(Message::Toggle("b"));
        assert!(!i.is_open("b"));
        i.update(Message::Toggle("a"));
        i.update(Message::Close);
        assert!(!i.is_open("a"));
    }
}
