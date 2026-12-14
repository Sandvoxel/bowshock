//! Accordion (design/components/Inspector): numbered sections, one open at a time. A closed section is one row (chevron,
//! `02 POSITION`, summary); the open section is remembered per key (a part type, an analysis).

use std::collections::HashMap;

use iced::widget::text::{Ellipsis, Wrapping};
use iced::widget::{button, column, container, row, text, Space};
use iced::{Element, Fill, Padding, Theme, Widget};

use super::field::{chevron, rule};
use super::glyph::Tone;
use crate::theme::{self, MONO};
use crate::tokens::{SPACE_2, SPACE_3, TEXT_LABEL};

/// Which section of which accordion to open or toggle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Message {
    /// Ensure section `open` of accordion `key` is open (`None`: close all).
    Set {
        /// The accordion (a part type, an analysis).
        key: &'static str,
        /// The section's id, or `None` to close all sections.
        open: Option<&'static str>,
    },
    /// Toggle one section of accordion `key` without closing other open sections.
    Toggle {
        /// The accordion (a part type, an analysis).
        key: &'static str,
        /// The section id to toggle.
        id: &'static str,
        /// The default open section used when `key` has no recorded state yet.
        default: Option<&'static str>,
    },
}

/// The remembered open sections of every accordion key. Multiple sections may be open at once.
#[derive(Debug, Clone, Default)]
pub struct Accordion {
    open: HashMap<&'static str, Vec<&'static str>>,
}

impl Accordion {
    /// Applies a press on a section head or programmatic section open.
    pub fn update(&mut self, message: Message) {
        match message {
            Message::Set { key, open } => {
                let list = self.open.entry(key).or_default();
                match open {
                    Some(id) => {
                        list.retain(|&x| x != id);
                        list.push(id);
                    }
                    None => list.clear(),
                }
            }
            Message::Toggle { key, id, default } => {
                let list = self.open.entry(key).or_insert_with(|| default.into_iter().collect());
                if let Some(pos) = list.iter().position(|&x| x == id) {
                    list.remove(pos);
                } else {
                    list.push(id);
                }
            }
        }
    }

    /// Whether section `id` of `key` is currently open.
    pub fn is_open(&self, key: &'static str, id: &'static str, default: Option<&'static str>) -> bool {
        match self.open.get(key) {
            Some(list) => list.contains(&id),
            None => default == Some(id),
        }
    }

    /// The most recently opened section of `key`, else `default`.
    pub fn open(&self, key: &'static str, default: Option<&'static str>) -> Option<&'static str> {
        match self.open.get(key) {
            Some(list) => list.last().copied(),
            None => default,
        }
    }

    /// The sections as a multi-open accordion for `key`: numbered in order, every open section expanded.
    pub fn view<'a, M: Clone + 'a>(
        &self,
        key: &'static str,
        default_open: Option<&'static str>,
        sections: Vec<Section<'a, M>>,
        wrap: impl Fn(Message) -> M,
    ) -> Element<'a, M> {
        let mut out: Vec<Element<'a, M>> = Vec::with_capacity(sections.len() * 3);
        for (i, section) in sections.into_iter().enumerate() {
            let is_open = self.is_open(key, section.id, default_open);
            if i > 0 {
                out.push(rule());
            }
            let press = wrap(Message::Toggle { key, id: section.id, default: default_open });
            out.push(head(i + 1, &section, is_open, press));
            if is_open {
                let fields = (section.body)();
                if !fields.is_empty() {
                    let pad = Padding { top: 0.0, right: SPACE_3, bottom: SPACE_3, left: SPACE_3 };
                    out.push(container(column(fields).spacing(SPACE_2)).padding(pad).width(Fill).boxed());
                }
            }
        }
        column(out).width(Fill).boxed()
    }
}

/// One section of an [`Accordion`].
pub struct Section<'a, M> {
    id: &'static str,
    title: &'a str,
    summary: String,
    tone: Tone,
    picking: bool,
    body: Box<dyn FnOnce() -> Vec<Element<'a, M>> + 'a>,
}

impl<'a, M> Section<'a, M> {
    /// A section: stable `id` (what is remembered), `title` (shown uppercase), one-line `summary` shown while closed, and a
    /// `body` that builds its fields when open.
    pub fn new(id: &'static str, title: &'a str, summary: impl Into<String>, body: impl FnOnce() -> Vec<Element<'a, M>> + 'a) -> Self {
        Section { id, title, summary: summary.into(), tone: Tone::Faint, picking: false, body: Box::new(body) }
    }

    /// Colours the closed summary in `tone` (`Tone::Warn` / `Tone::Err` when something inside needs attention).
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Shows the accent `PICKING…` tag in the head while a field inside is in reference pick mode.
    pub fn picking(mut self, picking: bool) -> Self {
        self.picking = picking;
        self
    }
}

/// The pressable head row of a section.
fn head<'a, M: Clone + 'a>(index: usize, section: &Section<'a, M>, open: bool, on_press: M) -> Element<'a, M> {
    let title_style: fn(&Theme) -> text::Style = if open { theme::ink } else { theme::muted };
    let title = text(format!("{index:02} {}", section.title.to_uppercase())).font(MONO).size(TEXT_LABEL).style(title_style).wrapping(Wrapping::None);
    let mut cells: Vec<Element<'a, M>> = vec![chevron(open), title.boxed()];
    if section.picking {
        cells.push(text("PICKING\u{2026}").font(MONO).size(TEXT_LABEL).style(theme::colored(|t| t.accent)).boxed());
    }
    if open || section.summary.is_empty() {
        cells.push(Space::new().width(Fill).boxed());
    } else {
        let tone = section.tone;
        let summary = text(section.summary.clone())
            .font(MONO)
            .size(TEXT_LABEL)
            .style(move |t: &Theme| text::Style { color: Some(tone.color(theme::tokens(t))), selection: None })
            .wrapping(Wrapping::None)
            .ellipsis(Ellipsis::End)
            .align_x(iced::alignment::Horizontal::Right)
            .width(Fill);
        cells.push(summary.boxed());
    }
    let face = row(cells).spacing(SPACE_2).align_y(iced::Center).width(Fill);
    let head = button(face).on_press(on_press).width(Fill).padding([SPACE_2, SPACE_3]).style(theme::ghost).boxed();
    super::target::mark(head, super::target::id(super::target::SECTION, section.title))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_shows_its_default_until_the_user_chooses_and_then_remembers() {
        let mut a = Accordion::default();
        assert_eq!(a.open("fin_set", Some("geometry")), Some("geometry"));
        a.update(Message::Set { key: "fin_set", open: Some("mass") });
        assert_eq!(a.open("fin_set", Some("geometry")), Some("mass"));
        // Another key keeps its own default.
        assert_eq!(a.open("body_tube", Some("geometry")), Some("geometry"));
    }

    #[test]
    fn closing_the_default_section_stays_closed() {
        let mut a = Accordion::default();
        a.update(Message::Set { key: "nose", open: None });
        assert_eq!(a.open("nose", Some("geometry")), None);
    }

    #[test]
    fn opening_a_section_closes_the_one_that_was_open() {
        let mut a = Accordion::default();
        a.update(Message::Set { key: "nose", open: Some("geometry") });
        a.update(Message::Set { key: "nose", open: Some("position") });
        assert_eq!(a.open("nose", None), Some("position"));
    }
}
