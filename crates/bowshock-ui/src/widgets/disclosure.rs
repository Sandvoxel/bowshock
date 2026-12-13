//! Disclosure row: a quiet `▸ Advanced` line that expands rarely used fields in place; lighter than an
//! [`accordion`](super::accordion) section, any number open at once.

use std::collections::HashSet;

use iced::widget::text::{Ellipsis, Wrapping};
use iced::widget::{button, column, row, text, Space};
use iced::{Element, Fill, Right, Theme, Widget};

use super::field::chevron;
use crate::theme::{self, MONO};
use crate::tokens::{SPACE_1, SPACE_2, TEXT_BODY, TEXT_LABEL};

/// Which disclosure rows are open. Plain state: keep one in the screen, flip keys with [`Disclosed::toggle`].
#[derive(Debug, Clone, Default)]
pub struct Disclosed(HashSet<&'static str>);

impl Disclosed {
    /// Whether the row `key` is open.
    pub fn is_open(&self, key: &'static str) -> bool {
        self.0.contains(key)
    }

    /// Opens the row `key`, or closes it if it was open.
    pub fn toggle(&mut self, key: &'static str) {
        if !self.0.remove(key) {
            self.0.insert(key);
        }
    }
}

/// The standard `Advanced` row: `on_toggle` is published when the head is pressed, `fields` show below it while `open`.
pub fn advanced<'a, M: Clone + 'a>(open: bool, on_toggle: M, fields: Vec<Element<'a, M>>) -> Element<'a, M> {
    disclosure("Advanced", None, open, on_toggle, fields)
}

/// A disclosure row with its own `label` (`Fillet`, `Shoulders`) and an optional one-line `hint` at the right while it is closed
/// (`none`, `3 mm`).
pub fn disclosure<'a, M: Clone + 'a>(label: &'a str, hint: Option<String>, open: bool, on_toggle: M, fields: Vec<Element<'a, M>>) -> Element<'a, M> {
    let mut cells: Vec<Element<'a, M>> =
        vec![chevron(open), text(label).size(TEXT_BODY).style(theme::muted).wrapping(Wrapping::None).ellipsis(Ellipsis::End).boxed()];
    // The hint takes the free width and is cut short with `…` when it does not fit, never wrapped.
    match hint.filter(|_| !open) {
        Some(hint) => cells.push(
            text(hint).font(MONO).size(TEXT_LABEL).style(theme::faint).width(Fill).align_x(Right).wrapping(Wrapping::None).ellipsis(Ellipsis::End).boxed(),
        ),
        None => cells.push(Space::new().width(Fill).boxed()),
    }
    let head = button(row(cells).spacing(SPACE_2).align_y(iced::Center).width(Fill))
        .on_press(on_toggle)
        .width(Fill)
        .padding([SPACE_1, SPACE_1])
        .style(|t: &Theme, s| theme::ghost(t, s));
    if open && !fields.is_empty() {
        column![head, column(fields).spacing(SPACE_2)].spacing(SPACE_2).width(Fill).boxed()
    } else {
        head.boxed()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggling_a_key_flips_only_that_key() {
        let mut d = Disclosed::default();
        d.toggle("fillet");
        assert!(d.is_open("fillet") && !d.is_open("tab"));
        d.toggle("fillet");
        assert!(!d.is_open("fillet"));
    }
}
