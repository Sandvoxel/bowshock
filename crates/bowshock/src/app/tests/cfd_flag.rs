//! The CFD switch: the `cfd` feature and Preferences > Experimental > CFD. Without both, no CFD entry point of Analyze answers.

use super::*;
use crate::app::Mode;
#[cfg(feature = "cfd")]
use bowshock_analyze::analyze::Message as Analyze;
#[cfg(feature = "cfd")]
use bowshock_app_core::aero::Method;

fn analyze_app(cfd: bool) -> App {
    let mut app = App::with_example();
    app.ctx.experimental_cfd = cfd;
    let _ = app.update(Message::Mode(Mode::Analyze));
    app
}

#[cfg(feature = "cfd")]
#[test]
fn the_cfd_table_method_cannot_be_chosen_while_cfd_is_off() {
    let mut app = analyze_app(false);
    assert!(!app.ctx.cfd_enabled());
    let _ = app.update(Message::Analyze(Analyze::Method(Method::CfdTable)));
    assert_eq!(app.analyze().method, Method::Extended, "the choice is ignored");
    let _ = app.update(Message::Analyze(Analyze::Resolve));
    let _ = app.update(Message::Analyze(Analyze::CompareWith(Method::CfdTable)));
    assert!(app.analyze().compare.is_none());
    assert!(app.analyze().cfd.solving.is_none(), "nothing solves");
}

#[test]
fn a_build_without_the_cfd_feature_ignores_the_setting() {
    let app = analyze_app(true);
    assert_eq!(app.ctx.cfd_enabled(), cfg!(feature = "cfd"));
}

#[cfg(feature = "cfd")]
#[test]
fn switching_cfd_off_takes_the_screen_back_to_the_method_before_it() {
    let mut app = analyze_app(true);
    let _ = app.update(Message::Analyze(Analyze::Method(Method::Barrowman)));
    let _ = app.update(Message::Analyze(Analyze::Method(Method::CfdTable)));
    assert_eq!(app.analyze().method, Method::CfdTable);
    let _ = app.update(Message::Analyze(Analyze::CompareWith(Method::Extended)));
    let _ = app.update(Message::Prefs(bowshock_chrome::prefs::Message::Cfd(false)));
    let _ = app.update(Message::Analyze(Analyze::Ignore));
    assert_eq!(app.analyze().method, Method::Barrowman);
    assert!(app.analyze().cfd.solving.is_none());
}
