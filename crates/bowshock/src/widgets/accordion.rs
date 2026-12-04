//! Accordion (design/components/Inspector, revamped): numbered sections of which one is open at a time. A closed section is a
//! single row: chevron, `02 POSITION` and a one-line summary of its values at the right; an open one shows its fields below the
//! row. Which section is open is remembered per **key** (a part type, an analysis), so selecting another part of the same type
//! comes back as it was left.
//!
//! The screen owns an [`Accordion`] in its state, routes [`Message`] to [`Accordion::update`] and builds the view each frame:
//!
//! ```ignore
//! // state:   accordion: Accordion
//! // message: Section(accordion::Message)  ->  self.accordion.update(m)
//! self.accordion.view(
//!     "fin_set",                       // key: one memory per part type
//!     Some("geometry"),                // open the first time this key is seen
//!     vec![
//!         Section::new("geometry", "Geometry", "Root 120 · Span 76.2", || vec![ /* fields */ ]),
//!         Section::new("position", "Position", "Top of Body tube", || vec![ /* fields */ ]),
//!     ],
//!     Message::Section,
//! )
//! ```

use std::collections::HashMap;

use iced::widget::text::{Ellipsis, Wrapping};
use iced::widget::{button, column, container, row, text, Space};
use iced::{Element, Fill, Padding, Theme, Widget};

use super::field::{chevron, rule};
use super::glyph::Tone;
use crate::theme::{self, MONO};
use crate::tokens::{SPACE_2, SPACE_3, TEXT_LABEL};

/// Which section of which accordion to open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Message {
    /// Section `open` of the accordion `key` is the open one now (`None`: every section closed).
    Set {
        /// The accordion (a part type, an analysis).
        key: &'static str,
        /// The section's id, or `None` to close the open one.
        open: Option<&'static str>,
    },
}

/// The remembered open section of every accordion key. Plain state (`Accordion::default()` remembers nothing, so every key shows its
/// default): keep one in the screen and route [`Message`] to [`Accordion::update`].
#[derive(Debug, Clone, Default)]
pub struct Accordion {
    open: HashMap<&'static str, Option<&'static str>>,
}

impl Accordion {
    /// Applies a press on a section head.
    pub fn update(&mut self, message: Message) {
        let Message::Set { key, open } = message;
        self.open.insert(key, open);
    }

    /// The id of the open section of `key`: what the user last chose, else `default`.
    pub fn open(&self, key: &'static str, default: Option<&'static str>) -> Option<&'static str> {
        self.open.get(key).copied().unwrap_or(default)
    }

    /// The sections as an accordion for `key`: numbered in the order given, the open one expanded, a hairline above every head but
    /// the first. `default_open` is the open section until the user chooses; `wrap` lifts [`Message`] into the screen's message.
    /// Only the open section's `body` closure is run.
    pub fn view<'a, M: Clone + 'a>(
        &self,
        key: &'static str,
        default_open: Option<&'static str>,
        sections: Vec<Section<'a, M>>,
        wrap: impl Fn(Message) -> M,
    ) -> Element<'a, M> {
        let open = self.open(key, default_open);
        let mut out: Vec<Element<'a, M>> = Vec::with_capacity(sections.len() * 3);
        for (i, section) in sections.into_iter().enumerate() {
            let is_open = open == Some(section.id);
            if i > 0 {
                out.push(rule());
            }
            let press = wrap(Message::Set { key, open: if is_open { None } else { Some(section.id) } });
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
    /// A section: `id` is its stable name inside the accordion (what is remembered), `title` the head (shown uppercase),
    /// `summary` the one line shown while it is closed (`Root 120 · Span 76.2`; empty for none), and `body` builds its fields
    /// when it is open.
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
