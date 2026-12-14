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

/// Height of a menu row.
pub const ROW_H: f32 = 28.0;
/// Vertical padding of a menu panel.
const PANEL_PAD_V: f32 = 5.0;
/// Horizontal padding of a menu panel.
const PANEL_PAD_H: f32 = 5.0;
/// Total height of a separator row (1 px rule + vertical air).
const SEP_H: f32 = 9.0;
/// The leading gutter of a menu that holds check marks.
const GUTTER_W: f32 = 18.0;

fn menu_width(menu: TopMenu) -> f32 {
    match menu {
        TopMenu::File => 244.0,
        TopMenu::Edit => 248.0,
        TopMenu::View => 268.0,
        TopMenu::Help => 204.0,
    }
}

fn flyout_width(group: MenuGroup) -> f32 {
    match group {
        MenuGroup::Examples => 292.0,
        MenuGroup::Recent => 268.0,
        MenuGroup::Import | MenuGroup::Export => 248.0,
    }
}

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

/// A row that opens a right-side flyout `group`; greyed when it would show nothing.
fn group(enabled: bool, label: &str, group: MenuGroup) -> Row {
    item_if(enabled, label, "▸", Message::SetGroup(Some(group)))
}

fn file_rows(ctx: &Ctx) -> Vec<Row> {
    vec![
        item("New", format!("{MOD}N"), Message::Request(Request::New)),
        item("Open…", format!("{MOD}O"), Message::Request(Request::Open)),
        group(!ctx.recent.paths().is_empty(), "Open recent", MenuGroup::Recent),
        group(true, "Examples", MenuGroup::Examples),
        Row::Separator,
        item("Save", format!("{MOD}S"), Message::Request(Request::Save)),
        item("Save as…", format!("{SHIFT}{MOD}S"), Message::Request(Request::SaveAs)),
        Row::Separator,
        group(true, "Import", MenuGroup::Import),
        group(true, "Export", MenuGroup::Export),
        item("Print / export PDF…", format!("{MOD}P"), Message::Request(Request::PrintOpen)),
    ]
}

/// The rows of a right-side flyout submenu under `File`.
pub fn submenu_rows(ctx: &Ctx, group: MenuGroup) -> Vec<Row> {
    match group {
        MenuGroup::Recent => ctx
            .recent
            .paths()
            .iter()
            .map(|p| {
                let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| p.display().to_string());
                let dir = p.parent().and_then(|d| d.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                Row::Item(Box::new(Item {
                    label: name,
                    hint: dir,
                    message: p.exists().then(|| Message::Request(Request::OpenRecent(p.clone()))),
                    checked: false,
                }))
            })
            .collect(),
        MenuGroup::Examples => bowshock_app_core::examples::ALL.iter().map(|e| item(e.name, e.blurb, Message::Request(Request::OpenExample(e.id)))).collect(),
        MenuGroup::Import => {
            vec![item("OpenRocket (.ork)…", "", Message::Request(Request::ImportOrk)), item("Assemblies (.bowasm)…", "", Message::Request(Request::ImportPick))]
        }
        MenuGroup::Export => {
            let cutouts = bowshock_app_core::cutouts::any_cutout(ctx.doc.rocket(), &ctx.selected_parts());
            vec![
                item("3D model (OBJ, STL)…", "", Message::Request(Request::ExportModel)),
                item_if(cutouts, "Cutouts of selection (PDF)…", "", Message::Request(Request::PrintSelection)),
                item("OpenRocket (.ork)…", "", Message::Request(Request::ExportOrk)),
                item("RASAero II (.CDX1)…", "", Message::Request(Request::ExportCdx1)),
            ]
        }
    }
}

fn edit_rows(ctx: &Ctx) -> Vec<Row> {
    let step = |verb: &str, label: Option<&str>| label.map_or(verb.to_string(), |s| format!("{verb} {}", s.to_lowercase()));
    let in_build = ctx.mode == Mode::Build && !ctx.in_hand && !ctx.doc.dragging();
    let copyable = in_build && matches!(ctx.selection, Selection::Part(_));
    let pasteable = in_build && ctx.assembly_doc.is_none() && bowshock_app_core::clipboard::has_fragment();
    let deletable = ctx.mode == Mode::Build && matches!(ctx.selection, Selection::Part(_));
    vec![
        item_if(ctx.doc.can_undo(), step("Undo", ctx.doc.undo_label()), format!("{MOD}Z"), Message::Request(Request::Undo)),
        item_if(ctx.doc.can_redo(), step("Redo", ctx.doc.redo_label()), format!("{SHIFT}{MOD}Z"), Message::Request(Request::Redo)),
        Row::Separator,
        item_if(copyable, "Copy", format!("{MOD}C"), Message::Request(Request::Copy)),
        item_if(pasteable, "Paste", format!("{MOD}V"), Message::Request(Request::Paste)),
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
    let open_group = (menu == TopMenu::File).then_some(ctx.menu_group).flatten();
    let flyout = open_group.map(|g| (g, submenu_rows(ctx, g))).filter(|(_, rs)| !rs.is_empty());
    // Every row of a menu with check marks leaves room for them.
    let gutter = menu == TopMenu::View;

    Some(
        iced::widget::responsive(move |size| {
            let logo_w = super::top_bar::fit(ctx, size.width).logo_w();
            let mut col = column![];
            let mut y = 0.0f32;
            let mut flyout_y = 0.0f32;
            for r in rows.iter().cloned() {
                let row_group = match &r {
                    Row::Item(it) => match it.message {
                        Some(Message::SetGroup(Some(g))) => Some(g),
                        _ => None,
                    },
                    _ => None,
                };
                if row_group.is_some() && row_group == open_group {
                    flyout_y = y;
                }
                y += if matches!(r, Row::Separator) { SEP_H } else { ROW_H };
                let active_group = row_group.is_some() && row_group == open_group;
                let view = row_view(r, gutter, active_group);
                let view = match row_group {
                    Some(g) if open_group != Some(g) => mouse_area(view).on_enter(Message::SetGroup(Some(g))).boxed(),
                    None if menu == TopMenu::File && open_group.is_some() => mouse_area(view).on_enter(Message::SetGroup(None)).boxed(),
                    _ => view,
                };
                col = col.push(view);
            }
            let width = menu_width(menu);
            let panel = container(mouse_area(col).on_press(Message::Nothing)).width(width).padding([PANEL_PAD_V, PANEL_PAD_H]).style(theme::overlay);
            let scrim = bowshock_ui::widgets::modal::scrim(Message::Request(Request::Menu(None)));
            let x = menu_x(menu, logo_w);
            let placed = container(panel).width(Fill).height(Fill).padding(Padding { top: TOPBAR_H, left: x, ..Padding::ZERO });
            let bar = container(label_row(Some(menu), true))
                .width(Fill)
                .height(TOPBAR_H)
                .padding(Padding { left: labels_x(logo_w), ..Padding::ZERO })
                .align_y(Center);
            let mut layers: Vec<Element<'a, Message>> = vec![scrim, placed.boxed()];
            if let Some((g, sub_rows)) = &flyout {
                let mut scol = column![];
                for sr in sub_rows.iter().cloned() {
                    scol = scol.push(row_view(sr, false, false));
                }
                let spanel =
                    container(mouse_area(scol).on_press(Message::Nothing)).width(flyout_width(*g)).padding([PANEL_PAD_V, PANEL_PAD_H]).style(theme::overlay);
                let splaced = container(spanel).width(Fill).height(Fill).padding(Padding { top: TOPBAR_H + flyout_y, left: x + width - 1.0, ..Padding::ZERO });
                layers.push(splaced.boxed());
            }
            layers.push(bar.boxed());
            Stack::with_children(layers).boxed()
        })
        .boxed(),
    )
}

fn row_view<'a>(row_: Row, gutter: bool, active: bool) -> Element<'a, Message> {
    match row_ {
        Row::Separator => container(container(Space::new()).width(Fill).height(1).style(theme::hairline)).width(Fill).padding([4.0, 6.0]).boxed(),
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
            let line = if gutter { row![lead, body].align_y(Center).height(Fill) } else { row![body].align_y(Center).height(Fill) };
            let style = move |theme: &Theme, status: button::Status| {
                let t = theme::tokens(theme);
                let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                let background = (hovered || active).then_some(Background::Color(t.bg_400));
                let text_color = if matches!(status, button::Status::Disabled) { t.ink_faint } else { t.ink };
                button::Style { background, text_color, border: iced::Border::default(), ..button::Style::default() }
            };
            let mut b = button(line).width(Fill).height(ROW_H).padding([0.0, 9.0]).style(style);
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
                Row::Item(i) => i.label.clone(),
                Row::Separator => "|".to_string(),
            })
            .collect()
    }

    fn message(rows: &[Row], label: &str) -> Option<Message> {
        rows.iter().find_map(|r| match r {
            Row::Item(i) if i.label == label => Some(i.message.clone()),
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
        assert!(matches!(message(&rows, "Examples"), Some(Message::SetGroup(Some(MenuGroup::Examples)))));
        assert!(matches!(message(&rows, "New"), Some(Message::Request(Request::New))));
        assert!(matches!(message(&rows, "Open…"), Some(Message::Request(Request::Open))));
        assert!(matches!(message(&rows, "Save"), Some(Message::Request(Request::Save))));
        assert!(matches!(message(&rows, "Save as…"), Some(Message::Request(Request::SaveAs))));
        assert!(matches!(message(&rows, "Print / export PDF…"), Some(Message::Request(Request::PrintOpen))));

        let ex = submenu_rows(&ctx, MenuGroup::Examples);
        let names: Vec<String> = bowshock_app_core::examples::ALL.iter().map(|e| e.name.to_string()).collect();
        assert_eq!(labels_of(&ex), names);
        for e in bowshock_app_core::examples::ALL {
            assert!(matches!(message(&ex, e.name), Some(Message::Request(Request::OpenExample(id))) if id == e.id), "{}", e.name);
        }
        let imp = submenu_rows(&ctx, MenuGroup::Import);
        assert_eq!(labels_of(&imp), ["OpenRocket (.ork)…", "Assemblies (.bowasm)…"]);
        assert!(matches!(message(&imp, "OpenRocket (.ork)…"), Some(Message::Request(Request::ImportOrk))));
        assert!(matches!(message(&imp, "Assemblies (.bowasm)…"), Some(Message::Request(Request::ImportPick))));
        let exp = submenu_rows(&ctx, MenuGroup::Export);
        assert_eq!(labels_of(&exp), ["3D model (OBJ, STL)…", "Cutouts of selection (PDF)…", "OpenRocket (.ork)…", "RASAero II (.CDX1)…"]);
        assert!(matches!(message(&exp, "3D model (OBJ, STL)…"), Some(Message::Request(Request::ExportModel))));
        assert!(message(&exp, "Cutouts of selection (PDF)…").is_none(), "greyed with nothing selected");
        assert!(matches!(message(&exp, "OpenRocket (.ork)…"), Some(Message::Request(Request::ExportOrk))));
        assert!(matches!(message(&exp, "RASAero II (.CDX1)…"), Some(Message::Request(Request::ExportCdx1))));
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
        assert!(matches!(message(&rows(TopMenu::File, &ctx), "Open recent"), Some(Message::SetGroup(Some(MenuGroup::Recent)))));
        let all = submenu_rows(&ctx, MenuGroup::Recent);
        std::fs::remove_file(&real).ok();
        let recents: Vec<&Item> = all.iter().filter_map(|r| if let Row::Item(i) = r { Some(&**i) } else { None }).collect();
        assert_eq!(recents.len(), 2);
        assert!(matches!(recents[0].message, Some(Message::Request(Request::OpenRecent(_)))));
        assert!(recents[1].message.is_none(), "a missing file is greyed");
    }

    /// The Edit menu: undo and redo are greyed with nothing to undo, Delete needs a selected part in Build mode.
    #[test]
    fn the_edit_menu_greys_what_cannot_run() {
        bowshock_app_core::clipboard::clear_test_clipboard();
        let mut ctx = Ctx::new();
        let rows_now = |ctx: &Ctx| rows(TopMenu::Edit, ctx);
        let r = rows_now(&ctx);
        assert_eq!(labels_of(&r).iter().filter(|l| *l != "|").count(), 9);
        assert!(message(&r, "Copy").is_none(), "nothing selected to copy");
        assert!(message(&r, "Paste").is_none(), "nothing on clipboard to paste");
        assert!(message(&r, "Delete").is_none());
        assert!(message(&r, "Group").is_none() && message(&r, "Ungroup").is_none(), "nothing selected to group or ungroup");
        assert!(message(&r, "Rename").is_some());
        assert!(matches!(message(&r, "Preferences…"), Some(Message::Request(Request::PrefsShow))));
        ctx.doc.edit("Rename rocket", |rk| rk.name = "x".to_string());
        let r = rows_now(&ctx);
        assert!(matches!(message(&r, "Undo rename rocket"), Some(Message::Request(Request::Undo))));
        assert!(message(&r, "Redo").is_none());

        bowshock_app_core::clipboard::write_fragment(b"stub", "Bowshock: Body tube").unwrap();
        let tube = ctx.doc.edit("Add tube", |rk| rk.insert(0, bowshock_model::PartKind::BodyTube { length: 0.3, diameter: 0.05 }).unwrap());
        ctx.select_one(Some(tube));
        let r = rows_now(&ctx);
        assert!(matches!(message(&r, "Copy"), Some(Message::Request(Request::Copy))));
        assert!(matches!(message(&r, "Paste"), Some(Message::Request(Request::Paste))));
        bowshock_app_core::clipboard::clear_test_clipboard();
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
