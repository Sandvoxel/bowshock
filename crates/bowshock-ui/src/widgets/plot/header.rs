use super::*;

/// The centre column behind a plot group: `bg-100`, no frame (the plots sit flush on it, as in the kit).
pub fn surface(theme: &Theme) -> container::Style {
    let t = theme::tokens(theme);
    container::Style { background: Some(t.bg_100.into()), text_color: Some(t.ink), ..container::Style::default() }
}

fn mono<'a, M: 'a>(content: impl text::IntoFragment<'a>, size: f32, color: impl Fn(&Tokens) -> Color + 'a) -> Element<'a, M> {
    text(content).font(MONO).size(size).style(move |theme: &Theme| text::Style { color: Some(color(theme::tokens(theme))), ..text::Style::default() }).boxed()
}

fn framed(color: fn(&Tokens) -> Color, background: fn(&Tokens) -> Option<Color>) -> impl Fn(&Theme) -> container::Style {
    move |theme| {
        let t = theme::tokens(theme);
        container::Style {
            background: background(t).map(Into::into),
            border: Border { color: color(t), width: 1.0, radius: 0.0.into() },
            ..container::Style::default()
        }
    }
}

fn keycap<'a, M: 'a>(label: &'a str) -> Element<'a, M> {
    container(mono(label, 10.0, |t| t.ink_muted)).padding([1, 4]).style(framed(|t| t.line_200, |t| Some(t.bg_300))).boxed()
}

fn crumb<'a>(label: String, level: usize, current: bool) -> Element<'a, PlotMessage> {
    button(mono(label, tokens::TEXT_LABEL, move |t| if current { t.ink } else { t.ink_muted }))
        .padding([2, 8])
        .on_press(PlotMessage::Jump(level))
        .style(move |theme, status| {
            let t = theme::tokens(theme);
            let hot = matches!(status, button::Status::Hovered | button::Status::Pressed);
            button::Style {
                background: Some(if hot { t.bg_400 } else { t.bg_100 }.into()),
                text_color: if current { t.ink } else { t.ink_muted },
                border: Border { color: if current { t.accent } else { t.line_200 }, width: 1.0, radius: 0.0.into() },
                ..button::Style::default()
            }
        })
        .boxed()
}

/// The group's header row: the zoom breadcrumb on the left, and on the right the hover x with key hints or, while a band
/// is showing, its range and width (`2.10 – 4.80 s · Δ 2.70 s`).
pub fn header<'a>(group: &PlotGroup, state: &PlotState) -> Element<'a, PlotMessage> {
    let (crumbs, hint) = header_parts(group, state, false);
    row![crumbs, Space::new().width(Length::Fill), hint].spacing(tokens::SPACE_3).align_y(iced::Center).boxed()
}

/// The two halves of [`header`]: the breadcrumb and the hints. `compact` leaves the hint empty because the screen draws the
/// selection with [`PlotView::selection_chip`].
pub fn header_parts<'a>(group: &PlotGroup, state: &PlotState, compact: bool) -> (Element<'a, PlotMessage>, Element<'a, PlotMessage>) {
    let last = state.depth() - 1;
    let mut crumbs: Vec<Element<'a, PlotMessage>> = Vec::new();
    for (i, (lo, hi)) in state.levels().iter().enumerate() {
        if i > 0 {
            crumbs.push(mono("›", tokens::TEXT_LABEL, |t| t.ink_faint));
        }
        crumbs.push(crumb(group.x.format_range(*lo, *hi), i, i == last));
    }

    let mut hint: Vec<Element<'a, PlotMessage>> = Vec::new();
    if compact {
        // Nothing: a compact header reserves no hint space (the view draws a selection chip on the band instead).
    } else if let Some((a, b)) = state.band() {
        let range = format!("{} · Δ {}", group.x.format_range(a, b), group.x.format_width(b - a));
        hint.push(mono(range, tokens::TEXT_LABEL, |t| t.accent));
        hint.push(keycap("Enter"));
        hint.push(mono("zoom", tokens::TEXT_LABEL, |t| t.ink_muted));
        hint.push(keycap("Esc"));
        hint.push(mono("clear", tokens::TEXT_LABEL, |t| t.ink_muted));
    } else {
        if let Some(x) = state.hover_x() {
            hint.push(mono(format!("hover {}", group.x.format(x)), tokens::TEXT_LABEL, |t| t.ink_muted));
        }
        hint.push(mono("drag x to select ·", tokens::TEXT_LABEL, |t| t.ink_faint));
        hint.push(keycap("Enter"));
        hint.push(mono("zoom ·", tokens::TEXT_LABEL, |t| t.ink_faint));
        hint.push(keycap("Esc"));
        hint.push(mono("back", tokens::TEXT_LABEL, |t| t.ink_faint));
    }

    let crumbs = row(crumbs).spacing(tokens::SPACE_2).align_y(iced::Center).boxed();
    let hint = row(hint).spacing(tokens::SPACE_2).align_y(iced::Center).boxed();
    (crumbs, hint)
}

/// The zoom breadcrumb, only while the plots are zoomed: at full range the range is the screen's own condition and a chip for it
/// would repeat it.
pub fn zoom_crumbs<'a>(group: &PlotGroup, state: &PlotState) -> Option<Element<'a, PlotMessage>> {
    state.is_zoomed().then(|| header_parts(group, state, true).0)
}

/// A legend row: a filled colour square and the name, per item, in text colours (never the series colour).
pub fn legend<'a, M: 'a>(items: &[(SeriesColor, String)]) -> Element<'a, M> {
    let entries: Vec<Element<'a, M>> = items
        .iter()
        .map(|(color, name)| {
            let color = *color;
            let swatch = container(Space::new())
                .width(8)
                .height(8)
                .style(move |theme| container::Style { background: Some(color.resolve(theme::tokens(theme)).into()), ..container::Style::default() });
            row![swatch, text(name.clone()).size(tokens::TEXT_BODY - 1.0).font(theme::SANS)].spacing(tokens::SPACE_1 + 2.0).align_y(iced::Center).boxed()
        })
        .collect();
    row(entries).spacing(tokens::SPACE_4).align_y(iced::Center).boxed()
}
