//! The File / Edit / View menu bar: the labels in the top bar and the dropdown under the open one, an overlay with a scrim.
//! The label row is drawn again above the scrim at the same place; x positions come from the constants below, shared with the top bar.

use iced::widget::{button, column, container, mouse_area, row, text, Space, Stack};
use iced::{Background, Center, Element, Fill, Padding, Theme, Widget};

use super::Message;
use bowshock_app_core::menu::{MenuGroup, PrefsSection, TopMenu};
use bowshock_app_core::{Ctx, Mode, Request, Selection};
use bowshock_ui::theme::{self, MONO};
use bowshock_ui::tokens::{CONTROL_H, SPACE_3, TEXT_BODY, TOPBAR_H};
use bowshock_ui::widgets::glyph::{icon, Mark, Tone};

/// Width of the logo container at the left of the bar (the mark, `BOWSHOCK` and the pre-alpha chip).
pub const LOGO_W: f32 = 200.0;
/// How far an expanded row's items are indented, px.
const SUB_INDENT: f32 = 14.0;
/// Width of each menu label.
pub const LABEL_W: f32 = 52.0;
/// The bar's side padding and the spacing between its regions.
pub const BAR_PAD: f32 = SPACE_3;
pub const BAR_SPACING: f32 = SPACE_3;
/// Width of a hairline rule in the bar.
pub const RULE_W: f32 = 1.0;
/// Left edge of the first label, after a logo `logo_w` wide.
fn labels_x(logo_w: f32) -> f32 {
    BAR_PAD + logo_w + BAR_SPACING + RULE_W + BAR_SPACING
}

/// Width of a menu panel.
const MENU_W: f32 = 300.0;
/// Height of a menu row.
pub const ROW_H: f32 = 26.0;
/// The leading gutter of a menu that holds check marks.
const GUTTER_W: f32 = 18.0;

/// The modifier a shortcut hint is written with.
const MOD: &str = if cfg!(target_os = "macos") { "⌘" } else { "Ctrl+" };
/// Shift's glyph in a hint.
const SHIFT: &str = if cfg!(target_os = "macos") { "⇧" } else { "Shift+" };

/// Left edge of the label of `menu`, and of its panel.
fn menu_x(menu: TopMenu, logo_w: f32) -> f32 {
    labels_x(logo_w) + TopMenu::ALL.iter().position(|m| *m == menu).unwrap_or(0) as f32 * LABEL_W
}

/// One selectable row.
#[derive(Debug, Clone)]
pub struct Item {
    pub label: String,
    pub hint: String,
    /// What a click sends; `None` is a greyed row.
    pub message: Option<Message>,
    /// The row is the current choice / switched on: it gets the accent check mark.
    pub checked: bool,
}

/// One line of a menu.
#[derive(Debug, Clone)]
pub enum Row {
    Item(Box<Item>),
    Separator,
    /// An item indented under a folded-out group (File > Examples).
    Sub(Box<Item>),
}

fn item(label: &str, hint: impl Into<String>, message: Message) -> Row {
    Row::Item(Box::new(Item { label: label.to_string(), hint: hint.into(), message: Some(message), checked: false }))
}

fn item_if(enabled: bool, label: impl Into<String>, hint: impl Into<String>, message: Message) -> Row {
    Row::Item(Box::new(Item { label: label.into(), hint: hint.into(), message: enabled.then_some(message), checked: false }))
}

fn choice(enabled: bool, checked: bool, label: &str, hint: &str, message: Message) -> Row {
    Row::Item(Box::new(Item { label: label.to_string(), hint: hint.to_string(), message: enabled.then_some(message), checked }))
}

/// The rows of `menu`.
pub fn rows(menu: TopMenu, ctx: &Ctx) -> Vec<Row> {
    match menu {
        TopMenu::File => file_rows(ctx),
        TopMenu::Edit => edit_rows(ctx),
        TopMenu::View => view_rows(ctx),
        TopMenu::Help => help_rows(),
    }
}

fn sub(label: impl Into<String>, hint: impl Into<String>, message: Option<Message>) -> Row {
    Row::Sub(Box::new(Item { label: label.into(), hint: hint.into(), message, checked: false }))
}

/// A row that folds `group` out or in; greyed when it would fold out nothing.
fn group(ctx: &Ctx, enabled: bool, label: &str, group: MenuGroup) -> Row {
    item_if(enabled, label, if ctx.menu_group == Some(group) { "▾" } else { "▸" }, Message::ToggleGroup(group))
}

fn file_rows(ctx: &Ctx) -> Vec<Row> {
    let open = |g: MenuGroup| ctx.menu_group == Some(g);
    let mut rows = vec![
        item("New", format!("{MOD}N"), Message::Request(Request::New)),
        item("Open…", format!("{MOD}O"), Message::Request(Request::Open)),
        group(ctx, !ctx.recent.paths().is_empty(), "Open recent", MenuGroup::Recent),
    ];
    if open(MenuGroup::Recent) {
        for p in ctx.recent.paths() {
            let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| p.display().to_string());
            let dir = p.parent().and_then(|d| d.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            rows.push(sub(name, dir, p.exists().then(|| Message::Request(Request::OpenRecent(p.clone())))));
        }
    }
    rows.push(group(ctx, true, "Examples", MenuGroup::Examples));
    if open(MenuGroup::Examples) {
        for e in bowshock_app_core::examples::ALL {
            rows.push(sub(e.name, e.blurb, Some(Message::Request(Request::OpenExample(e.id)))));
        }
    }
    rows.extend([
        Row::Separator,
        item("Save", format!("{MOD}S"), Message::Request(Request::Save)),
        item("Save as…", format!("{SHIFT}{MOD}S"), Message::Request(Request::SaveAs)),
        Row::Separator,
        group(ctx, true, "Import", MenuGroup::Import),
    ]);
    if open(MenuGroup::Import) {
        rows.push(sub("OpenRocket (.ork)…", "", Some(Message::Request(Request::ImportOrk))));
        rows.push(sub("Assemblies (.bowasm)…", "", Some(Message::Request(Request::ImportPick))));
    }
    rows.push(group(ctx, true, "Export", MenuGroup::Export));
    if open(MenuGroup::Export) {
        rows.push(sub("3D model (OBJ, STL)…", "", Some(Message::Request(Request::ExportModel))));
        let cutouts = bowshock_app_core::cutouts::any_cutout(ctx.doc.rocket(), &ctx.selected_parts());
        rows.push(sub("Cutouts of selection (PDF)…", "", cutouts.then_some(Message::Request(Request::PrintSelection))));
        rows.push(sub("OpenRocket (.ork)…", "", Some(Message::Request(Request::ExportOrk))));
        rows.push(sub("RASAero II (.CDX1)…", "", Some(Message::Request(Request::ExportCdx1))));
    }
    rows.push(item("Print / export PDF…", format!("{MOD}P"), Message::Request(Request::PrintOpen)));
    rows
}

fn edit_rows(ctx: &Ctx) -> Vec<Row> {
    let step = |verb: &str, label: Option<&str>| label.map_or(verb.to_string(), |s| format!("{verb} {}", s.to_lowercase()));
    let deletable = ctx.mode == Mode::Build && matches!(ctx.selection, Selection::Part(_));
    vec![
        item_if(ctx.doc.can_undo(), step("Undo", ctx.doc.undo_label()), format!("{MOD}Z"), Message::Request(Request::Undo)),
        item_if(ctx.doc.can_redo(), step("Redo", ctx.doc.redo_label()), format!("{SHIFT}{MOD}Z"), Message::Request(Request::Redo)),
        Row::Separator,
        item("Rename", "F2", Message::Request(Request::Rename)),
        item_if(deletable, "Delete", "", Message::Request(Request::Delete)),
        Row::Separator,
        item_if(bowshock_app_core::selection_set::can_group(ctx), "Group", format!("{MOD}G"), Message::Request(Request::Group)),
        item_if(bowshock_app_core::selection_set::can_ungroup(ctx), "Ungroup", format!("{SHIFT}{MOD}G"), Message::Request(Request::Ungroup)),
        Row::Separator,
        item("Preferences…", format!("{MOD},"), Message::Request(Request::PrefsShow)),
    ]
}

fn view_rows(ctx: &Ctx) -> Vec<Row> {
    let has_charges = !ctx.doc.rocket().charge_parts().is_empty();
    vec![
        choice(true, ctx.compare_configs, "Compare configurations in lanes", "", Message::ToggleCompare),
        Row::Separator,
        item_if(has_charges, "Ground tests…", format!("{SHIFT}{MOD}T"), Message::Request(Request::GroundTestsShow)),
    ]
}

fn help_rows() -> Vec<Row> {
    vec![
        item("About Bowshock…", "", Message::Request(Request::PrefsOpen(PrefsSection::About))),
        Row::Separator,
        item("Found an issue…", "", Message::Request(Request::ReportBug)),
    ]
}

/// The three labels as they sit in the top bar: `open` is the menu whose panel is showing. A click opens that menu, or closes it
/// when it is the open one.
pub fn labels<'a>(open: Option<TopMenu>) -> Element<'a, Message> {
    label_row(open, false)
}

fn label_row<'a>(open: Option<TopMenu>, hover_switches: bool) -> Element<'a, Message> {
    let mut cells = row![].spacing(0);
    for menu in TopMenu::ALL {
        let is_open = open == Some(menu);
        let style = move |theme: &Theme, status: button::Status| {
            if is_open {
                let t = theme::tokens(theme);
                button::Style { background: Some(Background::Color(t.bg_400)), text_color: t.ink, ..button::Style::default() }
            } else {
                theme::ghost(theme, status)
            }
        };
        let body = text(menu.label()).size(TEXT_BODY).width(Fill).align_x(Center);
        let click = Message::Request(Request::Menu(if is_open { None } else { Some(menu) }));
        let b = button(body).width(LABEL_W).height(CONTROL_H).padding([4.0, 0.0]).style(style).on_press(click);
        // Only the other labels switch on hover: a fresh `mouse_area` reports an enter on the next event of any kind, so one on
        // the open label would re-open its menu right after Escape closed it.
        let cell: Element<'a, Message> =
            if hover_switches && !is_open { mouse_area(b).on_enter(Message::Request(Request::Menu(Some(menu)))).boxed() } else { b.boxed() };
        cells = cells.push(cell);
    }
    cells.boxed()
}

/// The open menu over the window; `None` while all are closed.
pub fn overlay<'a>(ctx: &'a Ctx) -> Option<Element<'a, Message>> {
    let menu = ctx.menu?;
    let rows = rows(menu, ctx);
    // Every row of a menu with check marks leaves room for them.
    let gutter = menu == TopMenu::View;

    Some(
        iced::widget::responsive(move |size| {
            let logo_w = super::top_bar::fit(ctx, size.width).logo_w();
            let mut col = column![];
            for r in rows.iter().cloned() {
                col = col.push(row_view(r, gutter));
            }
            let panel = container(mouse_area(col).on_press(Message::Nothing)).width(MENU_W).style(theme::overlay);
            let scrim = bowshock_ui::widgets::modal::scrim(Message::Request(Request::Menu(None)));
            let placed = container(panel).width(Fill).height(Fill).padding(Padding { top: TOPBAR_H, left: menu_x(menu, logo_w), ..Padding::ZERO });
            let bar = container(label_row(Some(menu), true))
                .width(Fill)
                .height(TOPBAR_H)
                .padding(Padding { left: labels_x(logo_w), ..Padding::ZERO })
                .align_y(Center);
            Stack::with_children([scrim, placed.boxed(), bar.boxed()]).boxed()
        })
        .boxed(),
    )
}

fn row_view<'a>(row_: Row, gutter: bool) -> Element<'a, Message> {
    match row_ {
        Row::Separator => container(Space::new()).width(Fill).height(1).style(theme::hairline).boxed(),
        Row::Sub(it) => {
            let sub = row_view(Row::Item(it), gutter);
            container(sub).padding(Padding { left: SUB_INDENT, ..Padding::ZERO }).boxed()
        }
        Row::Item(it) => {
            let enabled = it.message.is_some();
            let mark: Element<'a, Message> = if it.checked { icon(Mark::Check, Tone::Accent, 13.0) } else { Space::new().boxed() };
            let lead = container(mark).width(GUTTER_W);
            let hint = text(it.hint)
                .font(MONO)
                .size(11.5)
                .style(if enabled { theme::muted } else { theme::faint })
                .wrapping(text::Wrapping::None)
                .ellipsis(text::Ellipsis::End);
            let body =
                row![text(it.label).size(12.5).wrapping(text::Wrapping::None).ellipsis(text::Ellipsis::End), Space::new().width(Fill), hint].align_y(Center);
            let line = if gutter { row![lead, body].align_y(Center) } else { row![body] };
            let style = |theme: &Theme, status: button::Status| {
                let t = theme::tokens(theme);
                let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                let background = hovered.then_some(Background::Color(t.bg_400));
                let text_color = if matches!(status, button::Status::Disabled) { t.ink_faint } else { t.ink };
                button::Style { background, text_color, border: iced::Border::default(), ..button::Style::default() }
            };
            let mut b = button(line).width(Fill).height(ROW_H).padding([0.0, 10.0]).style(style);
            if let Some(message) = it.message {
                b = b.on_press(message);
            }
            b.boxed()
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    fn labels_of(rows: &[Row]) -> Vec<String> {
        rows.iter()
            .map(|r| match r {
                Row::Item(i) | Row::Sub(i) => i.label.clone(),
                Row::Separator => "|".to_string(),
            })
            .collect()
    }

    fn message(rows: &[Row], label: &str) -> Option<Message> {
        rows.iter().find_map(|r| match r {
            Row::Item(i) | Row::Sub(i) if i.label == label => Some(i.message.clone()),
            _ => None,
        })?
    }

    /// The File menu's rows, in order, route to the right commands.
    #[test]
    fn the_file_menu_routes_to_commands() {
        let ctx = Ctx::new();
        let rows = rows(TopMenu::File, &ctx);
        let expected = ["New", "Open…", "Open recent", "Examples", "|", "Save", "Save as…", "|", "Import", "Export", "Print / export PDF…"];
        assert_eq!(labels_of(&rows), expected, "every group is folded away");
        assert!(message(&rows, "Open recent").is_none(), "nothing to fold out with no recent files");
        assert!(matches!(message(&rows, "Examples"), Some(Message::ToggleGroup(MenuGroup::Examples))));
        assert!(matches!(message(&rows, "New"), Some(Message::Request(Request::New))));
        assert!(matches!(message(&rows, "Open…"), Some(Message::Request(Request::Open))));
        assert!(matches!(message(&rows, "Save"), Some(Message::Request(Request::Save))));
        assert!(matches!(message(&rows, "Save as…"), Some(Message::Request(Request::SaveAs))));
        assert!(matches!(message(&rows, "Print / export PDF…"), Some(Message::Request(Request::PrintOpen))));

        let unfolded = |g: MenuGroup| {
            let mut ctx = Ctx::new();
            ctx.menu_group = Some(g);
            let rows = super::rows(TopMenu::File, &ctx);
            let shown = labels_of(&rows);
            let head = shown.iter().position(|l| l == "Examples").unwrap();
            (rows, shown, head)
        };
        let (rows, shown, at) = unfolded(MenuGroup::Examples);
        let names: Vec<String> = bowshock_app_core::examples::ALL.iter().map(|e| e.name.to_string()).collect();
        assert_eq!(shown[at + 1..at + 1 + names.len()], names[..]);
        for e in bowshock_app_core::examples::ALL {
            assert!(matches!(message(&rows, e.name), Some(Message::Request(Request::OpenExample(id))) if id == e.id), "{}", e.name);
        }
        let (rows, shown, _) = unfolded(MenuGroup::Import);
        let at = shown.iter().position(|l| l == "Import").unwrap();
        assert_eq!(shown[at + 1..at + 3], ["OpenRocket (.ork)…", "Assemblies (.bowasm)…"]);
        assert!(matches!(message(&rows, "OpenRocket (.ork)…"), Some(Message::Request(Request::ImportOrk))));
        assert!(matches!(message(&rows, "Assemblies (.bowasm)…"), Some(Message::Request(Request::ImportPick))));
        assert!(!shown.iter().any(|l| l == "3D model (OBJ, STL)…"), "only one group folds out");
        let (rows, shown, _) = unfolded(MenuGroup::Export);
        let at = shown.iter().position(|l| l == "Export").unwrap();
        assert_eq!(shown[at + 1..at + 5], ["3D model (OBJ, STL)…", "Cutouts of selection (PDF)…", "OpenRocket (.ork)…", "RASAero II (.CDX1)…"]);
        assert!(matches!(message(&rows, "3D model (OBJ, STL)…"), Some(Message::Request(Request::ExportModel))));
        assert!(message(&rows, "Cutouts of selection (PDF)…").is_none(), "greyed with nothing selected");
        assert!(matches!(message(&rows, "OpenRocket (.ork)…"), Some(Message::Request(Request::ExportOrk))));
        assert!(matches!(message(&rows, "RASAero II (.CDX1)…"), Some(Message::Request(Request::ExportCdx1))));
        let Some(Row::Item(save)) = rows.iter().find(|r| matches!(r, Row::Item(i) if i.label == "Save")) else { panic!() };
        assert_eq!(save.hint, format!("{MOD}S"));
    }

    /// A recent file that is gone is greyed (no message); one that exists opens.
    #[test]
    fn missing_recent_files_are_greyed() {
        let temp = |name: &str| -> PathBuf { std::env::temp_dir().join(format!("bowshock-{}-{name}", std::process::id())) };
        let real = temp("real.bowshock");
        std::fs::write(&real, "{}").unwrap();
        let mut ctx = Ctx::new();
        ctx.recent.push(&temp("gone.bowshock"));
        ctx.recent.push(&real);
        assert!(matches!(message(&rows(TopMenu::File, &ctx), "Open recent"), Some(Message::ToggleGroup(MenuGroup::Recent))));
        ctx.menu_group = Some(MenuGroup::Recent);
        let all = rows(TopMenu::File, &ctx);
        std::fs::remove_file(&real).ok();
        let recents: Vec<&Item> = all.iter().filter_map(|r| if let Row::Sub(i) = r { Some(&**i) } else { None }).collect();
        assert_eq!(recents.len(), 2);
        assert!(matches!(recents[0].message, Some(Message::Request(Request::OpenRecent(_)))));
        assert!(recents[1].message.is_none(), "a missing file is greyed");
    }

    /// The Edit menu: undo and redo are greyed with nothing to undo, Delete needs a selected part in Build mode.
    #[test]
    fn the_edit_menu_greys_what_cannot_run() {
        let mut ctx = Ctx::new();
        let rows_now = |ctx: &Ctx| rows(TopMenu::Edit, ctx);
        let r = rows_now(&ctx);
        assert_eq!(labels_of(&r).iter().filter(|l| *l != "|").count(), 7);
        assert!(message(&r, "Delete").is_none());
        assert!(message(&r, "Group").is_none() && message(&r, "Ungroup").is_none(), "nothing selected to group or ungroup");
        assert!(message(&r, "Rename").is_some());
        assert!(matches!(message(&r, "Preferences…"), Some(Message::Request(Request::PrefsShow))));
        ctx.doc.edit("Rename rocket", |rk| rk.name = "x".to_string());
        let r = rows_now(&ctx);
        assert!(matches!(message(&r, "Undo rename rocket"), Some(Message::Request(Request::Undo))));
        assert!(message(&r, "Redo").is_none());
    }

    /// The View menu holds only what the tabs and the viewport toolbar do not: no mode or render-mode rows, no marker switches
    /// (CG and CP are always drawn), and the lanes comparison is a check mark that follows its state.
    #[test]
    fn the_view_menu_has_no_duplicates_of_the_toolbar() {
        let mut ctx = Ctx::new();
        let checked = |rows: &[Row]| -> Vec<String> {
            rows.iter().filter_map(|r| if let Row::Item(i) = r { i.checked.then(|| i.label.clone()) } else { None }).collect()
        };
        let r = rows(TopMenu::View, &ctx);
        let labels = labels_of(&r);
        for gone in ["Build", "Simulate", "Analyze", "3D", "2D", "Solid", "Cutaway", "X-ray", "Exploded"] {
            assert!(!labels.iter().any(|l| l == gone), "{gone} duplicates a toolbar control");
        }
        assert!(!labels.iter().any(|l| l.contains("marker")));
        assert!(checked(&r).is_empty());
        ctx.compare_configs = true;
        assert_eq!(checked(&rows(TopMenu::View, &ctx)), ["Compare configurations in lanes"]);
    }

    /// Ground tests in the View menu is disabled when the rocket has no charges and enabled once one is added.
    #[test]
    fn ground_tests_menu_item_requires_charges() {
        let mut ctx = Ctx::new();
        let r = rows(TopMenu::View, &ctx);
        assert!(message(&r, "Ground tests…").is_none(), "disabled without ejection charges");
        ctx.doc.edit("Add charge", |rk| {
            let tube = rk.insert(0, bowshock_model::PartKind::BodyTube { length: 0.4, diameter: 0.05 }).unwrap();
            rk.attach_internal(tube, 0.0, bowshock_model::InternalKind::EjectionCharge { setup: Default::default() }).unwrap()
        });
        let r = rows(TopMenu::View, &ctx);
        assert!(matches!(message(&r, "Ground tests…"), Some(Message::Request(Request::GroundTestsShow))));
    }

    /// The Help menu holds About Bowshock and Found an issue.
    #[test]
    fn the_help_menu_routes_to_about_and_report_bug() {
        let ctx = Ctx::new();
        let r = rows(TopMenu::Help, &ctx);
        assert_eq!(labels_of(&r), ["About Bowshock…", "|", "Found an issue…"]);
        assert!(matches!(message(&r, "About Bowshock…"), Some(Message::Request(Request::PrefsOpen(PrefsSection::About)))));
        assert!(matches!(message(&r, "Found an issue…"), Some(Message::Request(Request::ReportBug))));
    }
}
