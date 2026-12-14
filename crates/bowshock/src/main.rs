// Release builds on Windows are a GUI-subsystem program (no console window); `platform::attach_console` brings the output of the
// command-line modes (`drive`, `import`, ...) back when started from a terminal.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
//! Bowshock desktop app: the rocket builder. Layout and styling follow `design/` (the Bowshock UI kit).
// wgpu-core's auto-trait chain (Pipeline: Sync -> ... -> Hub: Send) exceeds the default depth on current nightly.
#![recursion_limit = "256"]

mod app;
mod drive;
mod gallery;
mod platform;
mod plot_demo;

use iced::Size;
use iced::Theme;

use app::{App, Message};
use bowshock_ui::theme::SANS;

const USAGE: &str =
    "usage: bowshock [--example] [--welcome]             open the app (optionally with the example rocket loaded, or showing the first-launch welcome)
       bowshock <file>                                open the app on a document (.bowshock, .ork, or an assembly's .bowasm)
       bowshock drive [--example] [--welcome] <script> [out-dir]  run a UI script headless, saving screenshots (see src/drive.rs)
       bowshock gallery [script [out-dir]]            the widget gallery
       bowshock import <file.ork> <out.bowshock>      convert an OpenRocket design (warnings on stderr)
       bowshock export-ork <file> <out.ork>           write a document (.bowshock or .ork) as an OpenRocket design (what it cannot hold on stderr)
       bowshock icons <out-dir>                       write bowshock.ico, bowshock.icns and bowshock.png (the application icon files)
       bowshock thumbnail <file> <out.png> <width>    write a file's preview image (the stored one, else drawn at width x width*5/16)";

fn main() -> std::process::ExitCode {
    if std::env::args_os().len() > 1 {
        platform::attach_console();
    }
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    // `--example` loads the built-in example rocket first (also the way a drive script gets one: it cannot press Ctrl+E).
    let example = args.iter().any(|a| a == "--example");
    // `--welcome` shows the first-launch welcome on this start, for testing it without deleting the settings file.
    if args.iter().any(|a| a == "--welcome") {
        app::env::set_cli_welcome();
    }
    args.retain(|a| a != "--example" && a != "--welcome");
    match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        [] => match app(example, true).run() {
            Ok(()) => std::process::ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("bowshock: {e}");
                std::process::ExitCode::FAILURE
            }
        },
        ["drive", script, rest @ ..] if rest.len() <= 1 => {
            let out = std::path::Path::new(rest.first().copied().unwrap_or("out/drive"));
            match drive::run_with(&app(example, false), std::path::Path::new(script), out, wheel) {
                Ok(()) => std::process::ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("bowshock drive: {e}");
                    std::process::ExitCode::FAILURE
                }
            }
        }
        // `bowshock <file>`: the windowed app on that document (a `.bowshock`, an `.ork`, or an assembly's `.bowasm`).
        [file] if std::path::Path::new(file).is_file() => {
            app::env::set_cli_open(std::path::PathBuf::from(file));
            match app(example, true).run() {
                Ok(()) => std::process::ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("bowshock: {e}");
                    std::process::ExitCode::FAILURE
                }
            }
        }
        ["thumbnail", input, output, size] => match size.parse::<u32>() {
            Ok(size) if size > 0 => match thumbnail(std::path::Path::new(input), std::path::Path::new(output), size) {
                Ok(()) => std::process::ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("bowshock thumbnail: {e}");
                    std::process::ExitCode::FAILURE
                }
            },
            _ => {
                eprintln!("{USAGE}");
                std::process::ExitCode::from(2)
            }
        },
        ["import", ork, out] => import_ork(std::path::Path::new(ork), std::path::Path::new(out)),
        ["export-ork", input, out] => match export_ork(std::path::Path::new(input), std::path::Path::new(out)) {
            Ok(()) => std::process::ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("bowshock export-ork: {e}");
                std::process::ExitCode::FAILURE
            }
        },
        ["icons", dir] => match bowshock_ui::icons::write_all(std::path::Path::new(dir)) {
            Ok(()) => {
                println!("wrote {dir}/bowshock.ico, {dir}/bowshock.icns and {dir}/bowshock.png");
                std::process::ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("bowshock icons: {dir}: {e}");
                std::process::ExitCode::FAILURE
            }
        },
        ["gallery"] => match gallery::app().run() {
            Ok(()) => std::process::ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("bowshock gallery: {e}");
                std::process::ExitCode::FAILURE
            }
        },
        ["gallery", script, rest @ ..] if rest.len() <= 1 => {
            let out = std::path::Path::new(rest.first().copied().unwrap_or("out/gallery"));
            match drive::run(&gallery::app(), std::path::Path::new(script), out) {
                Ok(()) => std::process::ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("bowshock gallery: {e}");
                    std::process::ExitCode::FAILURE
                }
            }
        }
        _ => {
            eprintln!("{USAGE}");
            std::process::ExitCode::from(2)
        }
    }
}

/// `bowshock thumbnail`: writes the PNG stored in a `.bowshock` / `.bowasm`, or draws one when the file has none.
fn thumbnail(input: &std::path::Path, output: &std::path::Path, size: u32) -> Result<(), String> {
    let bytes = std::fs::read(input).map_err(|e| format!("{}: {e}", input.display()))?;
    let stored = bowshock_model::peek(&bytes).map_err(|e| format!("{}: {e}", input.display()))?.thumbnail;
    let png = match stored {
        Some(png) => png,
        None => {
            let rocket = if input.extension().is_some_and(|e| e.eq_ignore_ascii_case("bowasm")) {
                bowshock_model::AssemblyDef::from_bytes(&bytes).map_err(|e| format!("{}: {e}", input.display()))?.to_rocket()
            } else {
                bowshock_model::Rocket::from_bytes(&bytes).map_err(|e| format!("{}: {e}", input.display()))?
            };
            bowshock_app_core::thumbnail::render(&rocket, size, size * 5 / 16)
        }
    };
    std::fs::write(output, png).map_err(|e| format!("{}: {e}", output.display()))
}

/// `bowshock export-ork`: writes a `.bowshock` (or an `.ork`, imported first) as an OpenRocket design.
fn export_ork(input: &std::path::Path, out: &std::path::Path) -> Result<(), String> {
    let bytes = std::fs::read(input).map_err(|e| format!("{}: {e}", input.display()))?;
    let rocket = if input.extension().is_some_and(|e| e.eq_ignore_ascii_case("ork")) {
        bowshock_model::ork::import(&bytes).map_err(|e| format!("{}: {e}", input.display()))?.rocket
    } else {
        bowshock_model::Rocket::from_bytes(&bytes).map_err(|e| format!("{}: {e}", input.display()))?
    };
    let mut db = bowshock_motors::MotorDb::bundled();
    if let Some(dir) = app::physics::user_motors_dir() {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            if entry.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("eng")) {
                let _ = db.load_eng_file(entry.path());
            }
        }
    }
    let export = bowshock_app_core::ork_export::export(&rocket, &db);
    std::fs::write(out, &export.bytes).map_err(|e| format!("{}: {e}", out.display()))?;
    for w in &export.warnings {
        eprintln!("warning: {w}");
    }
    Ok(())
}

/// `bowshock import`: converts an OpenRocket `.ork` into a `.bowshock` document. What could not be carried over is listed on
/// stderr, with the motors the design uses and whether the bundled database or `$BOWSHOCK_MOTORS_DIR` holds them.
fn import_ork(ork: &std::path::Path, out: &std::path::Path) -> std::process::ExitCode {
    let imp = match bowshock_model::ork::import_file(ork) {
        Ok(imp) => imp,
        Err(e) => {
            eprintln!("bowshock import: {}: {e}", ork.display());
            return std::process::ExitCode::FAILURE;
        }
    };
    if let Err(e) = std::fs::write(out, imp.rocket.to_bytes()) {
        eprintln!("bowshock import: {}: {e}", out.display());
        return std::process::ExitCode::FAILURE;
    }
    for w in &imp.warnings {
        eprintln!("warning: {w}");
    }
    let mut db = bowshock_motors::MotorDb::bundled();
    if let Some(dir) = app::physics::user_motors_dir() {
        for motor in bowshock_motors::load_cached(&dir).0 {
            db.upsert(motor);
        }
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            if entry.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("eng")) {
                let _ = db.load_eng_file(entry.path());
            }
        }
    }
    for m in &imp.motors {
        let known = db.motors.iter().any(|k| k.designation.eq_ignore_ascii_case(&m.designation));
        eprintln!(
            "motor {} ({}): {}",
            m.designation,
            m.manufacturer,
            if known { "found" } else { "NOT in the motor database; add its .eng to $BOWSHOCK_MOTORS_DIR" }
        );
    }
    println!("{} -> {} ({} warnings)", ork.display(), out.display(), imp.warnings.len());
    std::process::ExitCode::SUCCESS
}

/// The application; with `example` the built-in example rocket is loaded at start, and `BOWSHOCK_OPEN=<file>` opens a document.
/// A `wheel` line of a drive script: the notches scrolled over the 3D replay, zooming about `offset` px from its centre.
fn wheel(notches: f32, (x, y): (f32, f32)) -> Option<Message> {
    use bowshock_app_core::render::scene::Nav;
    use bowshock_simulate::simulate::replay::ReplayMsg;
    let zoom = Nav::Zoom { factor: 1.2f32.powf(notches), offset: iced::Vector::new(x, y) };
    Some(Message::Simulate(bowshock_simulate::simulate::Message::Replay(ReplayMsg::Nav(zoom))))
}

fn app(example: bool, interactive: bool) -> iced::Application<impl iced::Program<State = App, Message = Message, Theme = Theme>> {
    if interactive {
        if let Some(log_dir) = app::env::default_log_dir() {
            bowshock_app_core::diagnostics::init(log_dir);
        }
        bowshock_app_core::diagnostics::install_panic_hook();
        bowshock_app_core::diagnostics::log(
            bowshock_app_core::diagnostics::Level::Info,
            "app",
            format!("Starting {}", bowshock_app_core::diagnostics::system_summary()),
        );
        let env = app::env::Env::from_process(true);
        let show = |p: &Option<std::path::PathBuf>| p.as_ref().map_or_else(|| "(off)".to_string(), |p| p.display().to_string());
        bowshock_app_core::diagnostics::log(
            bowshock_app_core::diagnostics::Level::Info,
            "app",
            format!(
                "Settings {} · logs {} · recovery {} · history {} · opened with {}",
                show(&env.settings_file),
                show(&app::env::default_log_dir()),
                show(&env.recovery_dir),
                show(&env.history_dir),
                env.open_path.as_ref().map_or_else(|| "no file".to_string(), |p| p.display().to_string()),
            ),
        );
        platform::accept_opened_files();
    }
    iced::application(
        move || {
            if interactive {
                platform::set_dock_icon();
            }
            App::boot(example, interactive)
        },
        App::update,
        App::view,
    )
    .title("Bowshock")
    .theme(App::theme)
    .subscription(App::subscription)
    .fonts(bowshock_ui::theme::FONTS)
    .font(SANS)
    .window(iced::window::Settings {
        size: Size::new(1280.0, 800.0),
        min_size: Some(Size::new(bowshock_chrome::chrome::MIN_WIDTH, 640.0)),
        icon: bowshock_ui::logo::window_icon(),
        // A close request goes through the app, which asks about unsaved changes before exiting.
        exit_on_close_request: false,
        // Windows and Linux draw the title bar themselves (see `chrome::window_frame`).
        decorations: !bowshock_chrome::chrome::OWN_TITLE_BAR,
        #[cfg(windows)]
        platform_specific: iced::window::settings::PlatformSpecific { undecorated_shadow: true, ..Default::default() },
        ..iced::window::Settings::default()
    })
}
