//! Preferences > About: the version (and how far along the app is), the check for a newer release, reporting a bug, and the
//! credits: where the motor data comes from and the licence. See [`bowshock_app_core::update`].

use iced::widget::{column, container, row, text, Space};
use iced::{Center, Element, Fill, Widget};

use super::{card, group, setting, Message};
use bowshock_app_core::update::{self, UpdateStatus, STAGE, VERSION};
use bowshock_app_core::Ctx;
use bowshock_ui::theme::{self, MONO};
use bowshock_ui::tokens::{SPACE_2, SPACE_3, TEXT_BODY};
use bowshock_ui::widgets::button::{button as push, Weight};
use bowshock_ui::widgets::field::checkbox;

/// What the app says about trusting its numbers: the top bar's notice and this page say the same.
pub const VERIFY_NOTE: &str = "Bowshock is pre-alpha software. Its predictions have not been validated for flight safety: check stability and \
                               apogee with another tool or by hand before you fly.";

/// The version and the update check.
pub fn updates(ctx: &Ctx) -> Element<'_, Message> {
    let version =
        row![text(format!("Bowshock {VERSION}")).font(MONO).size(TEXT_BODY), text(STAGE).size(12.0).style(theme::muted)].spacing(SPACE_2).align_y(Center);
    let (status, action): (String, Element<'_, Message>) = match &ctx.update {
        UpdateStatus::NotChecked => ("Not checked yet.".into(), push("Check now", Weight::Secondary).on_press(Message::CheckUpdates).into()),
        UpdateStatus::Checking => ("Checking…".into(), push("Check now", Weight::Secondary).into()),
        UpdateStatus::UpToDate => ("This is the latest release.".into(), push("Check again", Weight::Ghost).on_press(Message::CheckUpdates).into()),
        UpdateStatus::Available { version, url, asset } => {
            let control: Element<'_, Message> = if asset.is_some() {
                row![
                    Element::from(push("Release page", Weight::Ghost).on_press(Message::OpenUrl(url.clone()))),
                    Element::from(push("Install & restart", Weight::Primary).on_press(Message::InstallUpdate)),
                ]
                .spacing(SPACE_2)
                .align_y(Center)
                .boxed()
            } else {
                push("Download", Weight::Primary).on_press(Message::OpenUrl(url.clone())).into()
            };
            (format!("Bowshock {version} is available."), control)
        }
        UpdateStatus::Downloading { version } => {
            let label = format!("Downloading v{version}…");
            (label.clone(), push(label, Weight::Secondary).into())
        }
        UpdateStatus::Installing { version } => {
            let label = format!("Installing v{version}…");
            (label.clone(), push(label, Weight::Secondary).into())
        }
        UpdateStatus::Failed(why) => (
            why.clone(),
            row![
                Element::from(push("Release page", Weight::Ghost).on_press(Message::OpenUrl(update::RELEASES_URL.to_string()))),
                Element::from(push("Try again", Weight::Secondary).on_press(Message::CheckUpdates)),
            ]
            .spacing(SPACE_2)
            .align_y(Center)
            .boxed(),
        ),
    };
    let rows = vec![
        setting("Version", None, version.boxed()),
        status_row("Updates", status, action),
        container(checkbox("Check for updates at start-up", ctx.settings.check_updates, Message::CheckUpdatesAtStart))
            .padding([SPACE_3, SPACE_3])
            .width(Fill)
            .boxed(),
    ];
    group("VERSION", card(rows), Some("Updates are downloaded from the releases page; nothing is installed without you."))
}

/// A [`setting`] row whose note is built at draw time (the check's outcome).
fn status_row<'a>(label: &'a str, note: String, control: Element<'a, Message>) -> Element<'a, Message> {
    let names = column![text(label).size(TEXT_BODY).style(theme::ink), text(note).size(12.0).style(theme::muted)].spacing(2).width(Fill);
    container(row![names, Space::new().width(SPACE_3).height(20), control].align_y(Center)).padding([SPACE_3, SPACE_3]).width(Fill).boxed()
}

/// Reporting a bug.
pub fn report() -> Element<'static, Message> {
    let open = push("Report a bug", Weight::Secondary).on_press(Message::ReportBug);
    let rows = vec![setting(
        "Found a problem?",
        Some("Opens the bug report form: say what happened, and choose whether to include the log and the open rocket."),
        open.into(),
    )];
    group("FEEDBACK", card(rows), None)
}

/// The motor data's source, the licence, and the note on verifying results.
pub fn credits() -> Element<'static, Message> {
    let thrustcurve = push("ThrustCurve.org", Weight::Ghost).on_press(Message::OpenUrl(update::THRUSTCURVE_URL.to_string()));
    let source = push("Source code", Weight::Ghost).on_press(Message::OpenUrl("https://github.com/Sandvoxel/bowshock".to_string()));
    let rows = vec![
        setting(
            "Motor data",
            Some("Thrust curves and motor data courtesy of ThrustCurve.org, compiled by John Coker from certification and manufacturer data."),
            thrustcurve.into(),
        ),
        setting("Licence", Some("Bowshock is free software under the GNU AGPL v3 or later: you may use, change and share it; shared or hosted versions must publish their source."), source.into()),
        container(column![text("Verify your results").size(TEXT_BODY).style(theme::ink), text(VERIFY_NOTE).size(12.0).style(theme::muted)].spacing(2))
            .padding([SPACE_3, SPACE_3])
            .width(Fill)
            .boxed(),
    ];
    column![group("CREDITS", card(rows), None), Space::new().height(SPACE_2)].boxed()
}
