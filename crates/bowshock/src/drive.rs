//! `bowshock drive <script> [out-dir]`: run the app headless from a script and save screenshots, so the UI can be
//! exercised and inspected without a display (by people, CI, or coding agents).
//!
//! The script is iced's `.ice` instruction syntax plus a few directives, one per line:
//!
//! ```text
//! viewport 1280x800        # logical size; only before the first instruction (default 1280x800)
//! scale 2                  # screenshot scale factor (default 2)
//! click "Cutaway"          # iced instructions: click/move/press/release <target>, type "text", type enter, expect "text"
//! click (640, 400)         # a target is "text", #widget-id, or (x, y) in logical px
//! click tile "Nose cone"   # a named target of a family (below)
//! screenshot cutaway.png   # save a PNG into the output directory
//! wheel 6 (-67, 158)       # scroll the wheel 6 notches (negative: back) over the 3D view, at an offset in px from its centre
//! # comment
//! ```
//!
//! ## Targets
//!
//! Prefer a name to a coordinate: a name follows the widget when the layout moves. Where text cannot say what a thing is (an icon
//! tile, the closed face of a dropdown, a bar drawn on a canvas) the widget carries a drive target (`widgets/target.rs`):
//!
//! * **`#id`** for a one-off widget: `click #shell-view` (the viewport's shell-view select), `#snap-step` (its snap-step select),
//!   `#compare-menu` / `#export-menu` (Analyze's `Compare ▾` / `Export ▾` triggers), `#inspector-more` (the Inspector header's
//!   `…`), `#inspector-pencil` (its rename pencil), `#parts-search` (the bin's search field), `#prefs-search` (Preferences' search box).
//! * **`<kind> "<name>"`** for a family, with `click`, `press`, `release` or `move` (and `right` for a right click):
//!   * `tile "Nose cone"`: a parts-bin tile or row, by the name its hover tip shows (`tile "H128W"` for a motor row);
//!   * `rail "Fins & guides"`: a bin category button (`Airframe`, `Fins & guides`, `Internal`, `Recovery`, `Mass`, `Presets`);
//!   * `lane "Fin set"`: a bar of Station Lanes, by its part's name without the count (`Fin set ×3` is `Fin set`). The second bar of
//!     one name is `lane "Centering ring" 2`; a bar's resize edge is `lane "Body tube" aft` (or `fore`), and both go together:
//!     `lane "Body tube" 2 fore`. A press on the bar itself lands at its centre.
//!
//! A target the screen does not show (another bin category, a bar scrolled away) fails the run like any other: `failed.png` shows
//! the screen it looked at.
//!
//! Rendering uses iced's headless renderer, the same one the window uses (`ICED_TEST_BACKEND` selects it).

use std::path::{Path, PathBuf};
use std::{fmt, fs};

use iced::Program;
use iced::{Size, Theme};
use iced_test::emulator::{self, Emulator};
use iced_test::futures::futures::channel::mpsc;
use iced_test::futures::futures::executor;
use iced_test::futures::futures::StreamExt;
use iced_test::instruction::{Interaction, Mouse, Target};
use iced_test::Instruction;

use bowshock_ui::widgets::target;

enum Step {
    Run(Instruction),
    /// A wheel scroll over the 3D view: notches and the offset (px) from its centre the zoom keeps still. The program turns it into a
    /// message ([`run_with`]).
    Wheel(f32, (f32, f32)),
    Screenshot(PathBuf),
}

#[derive(Debug)]
pub struct Error(String);

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

struct Script {
    viewport: Size,
    scale: f32,
    steps: Vec<Step>,
}

fn parse(source: &str, out_dir: &Path) -> Result<Script, Error> {
    let mut script = Script { viewport: Size::new(1280.0, 800.0), scale: 2.0, steps: Vec::new() };
    for (n, raw) in source.lines().enumerate() {
        let line = raw.trim();
        let at = |msg: String| Error(format!("line {}: {msg}: {line}", n + 1));
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(size) = line.strip_prefix("viewport ") {
            if !script.steps.is_empty() {
                return Err(at("viewport must come before the first instruction".into()));
            }
            let (w, h) = size.split_once('x').ok_or_else(|| at("expected WxH".into()))?;
            let parse = |s: &str| s.trim().parse::<f32>().map_err(|e| at(e.to_string()));
            script.viewport = Size::new(parse(w)?, parse(h)?);
        } else if let Some(scale) = line.strip_prefix("scale ") {
            script.scale = scale.trim().parse().map_err(|e: std::num::ParseFloatError| at(e.to_string()))?;
        } else if let Some(name) = line.strip_prefix("screenshot ") {
            script.steps.push(Step::Screenshot(out_dir.join(name.trim())));
        } else if let Some(rest) = line.strip_prefix("wheel ") {
            let (notches, offset) = rest.split_once(char::is_whitespace).map_or((rest, "(0, 0)"), |(n, o)| (n, o.trim()));
            let notches = notches.parse::<f32>().map_err(|e| at(e.to_string()))?;
            let (x, y) = offset.trim_matches(['(', ')']).split_once(',').ok_or_else(|| at("expected (x, y)".into()))?;
            let parse = |s: &str| s.trim().parse::<f32>().map_err(|e| at(e.to_string()));
            script.steps.push(Step::Wheel(notches, (parse(x)?, parse(y)?)));
        } else if let Some(named) = named_target(line) {
            script.steps.push(Step::Run(named.map_err(at)?));
        } else {
            script.steps.push(Step::Run(Instruction::parse(line).map_err(|e| at(e.to_string()))?));
        }
    }
    Ok(script)
}

/// `<verb> [right] <kind> "<name>" [<n>] [fore|aft]` (see the header): a mouse instruction on a named target. `None` when the line is not
/// of that shape (it may be an iced instruction), `Some(Err)` when it is but is malformed.
fn named_target(line: &str) -> Option<Result<Instruction, String>> {
    let (verb, rest) = line.split_once(char::is_whitespace)?;
    if !matches!(verb, "click" | "press" | "release" | "move") {
        return None;
    }
    let rest = rest.trim_start();
    let (button, rest) = match rest.strip_prefix("right") {
        Some(after) if after.starts_with(char::is_whitespace) => (iced::mouse::Button::Right, after.trim_start()),
        _ => (iced::mouse::Button::Left, rest),
    };
    let (kind, rest) = rest.split_once(char::is_whitespace)?;
    if !target::KINDS.contains(&kind) {
        return None;
    }
    Some(named(verb, button, kind, rest.trim()))
}

fn named(verb: &str, button: iced::mouse::Button, kind: &str, rest: &str) -> Result<Instruction, String> {
    let (name, tail) = rest.strip_prefix('"').and_then(|r| r.split_once('"')).ok_or(format!("expected {kind} \"name\""))?;
    // The id is `kind:name`, then `#n` for the nth of a name, then `:fore` / `:aft` for an edge.
    let (mut nth, mut zone) = (1, None);
    for word in tail.split_whitespace() {
        match (word, word.parse::<usize>()) {
            ("fore" | "aft", _) => zone = Some(word),
            (_, Ok(n)) if n >= 1 => nth = n,
            _ => return Err(format!("expected a number or fore / aft after the name, not {word:?}")),
        }
    }
    let mut id = format!("{kind}:{name}");
    if nth > 1 {
        id = format!("{id}#{nth}");
    }
    if let Some(zone) = zone {
        id = format!("{id}:{zone}");
    }
    let at = Target::Id(id);
    Ok(Instruction::Interact(Interaction::Mouse(match verb {
        "press" => Mouse::Press { button, target: Some(at) },
        "release" => Mouse::Release { button, target: Some(at) },
        "move" => Mouse::Move(at),
        _ => Mouse::Click { button, target: Some(at) },
    })))
}

/// Runs the script at `path` against `program`, writing screenshots into `out_dir`.
pub fn run<P>(program: &P, path: &Path, out_dir: &Path) -> Result<(), Error>
where
    P: Program<Theme = Theme> + 'static,
{
    run_with(program, path, out_dir, |_, _| None)
}

/// [`run`], with `wheel` turning a `wheel` line's notches and offset into the program's message for that scroll (`None`: the program
/// has nothing to scroll, which fails the script).
pub fn run_with<P>(program: &P, path: &Path, out_dir: &Path, wheel: impl Fn(f32, (f32, f32)) -> Option<P::Message>) -> Result<(), Error>
where
    P: Program<Theme = Theme> + 'static,
{
    let source = fs::read_to_string(path).map_err(|e| Error(format!("{}: {e}", path.display())))?;
    let script = parse(&source, out_dir)?;
    fs::create_dir_all(out_dir).map_err(|e| Error(format!("{}: {e}", out_dir.display())))?;

    let (sender, mut receiver) = mpsc::channel(1);
    let mut emulator = Emulator::new(sender, program, emulator::Mode::Zen, script.viewport);
    let mut steps = script.steps.iter();

    loop {
        let event = executor::block_on(receiver.next()).ok_or_else(|| Error("emulator stopped".into()))?;
        match event {
            emulator::Event::Action(action) => emulator.perform(program, action),
            emulator::Event::Failed(instruction) => {
                let failed = out_dir.join("failed.png");
                save(&mut emulator, program, script.scale, &failed)?;
                return Err(Error(format!("instruction failed: {instruction} (screen saved to {})", failed.display())));
            }
            emulator::Event::Ready => loop {
                match steps.next() {
                    None => return Ok(()),
                    Some(Step::Screenshot(file)) => {
                        save(&mut emulator, program, script.scale, file)?;
                        println!("{}", file.display());
                    }
                    Some(Step::Run(instruction)) => {
                        emulator.run(program, instruction);
                        break;
                    }
                    Some(Step::Wheel(notches, offset)) => {
                        let message = wheel(*notches, *offset).ok_or_else(|| Error("this program has no wheel".into()))?;
                        // A message needs no instruction's round trip: no `Ready` follows it, so on to the next step.
                        emulator.update(program, message);
                    }
                }
            },
        }
    }
}

fn save<P>(emulator: &mut Emulator<P>, program: &P, scale: f32, file: &Path) -> Result<(), Error>
where
    P: Program<Theme = Theme> + 'static,
{
    let theme = emulator.theme(program).unwrap_or(Theme::Dark);
    let shot = emulator.screenshot(program, &theme, scale);
    let io = |e: std::io::Error| Error(format!("{}: {e}", file.display()));
    let png_err = |e: png::EncodingError| Error(format!("{}: {e}", file.display()));
    let mut encoder = png::Encoder::new(fs::File::create(file).map_err(io)?, shot.size.width, shot.size.height);
    encoder.set_color(png::ColorType::Rgba);
    let mut writer = encoder.write_header().map_err(png_err)?;
    writer.write_image_data(&shot.rgba).map_err(png_err)?;
    writer.finish().map_err(png_err)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id_of(line: &str) -> Option<(String, iced::mouse::Button)> {
        match named_target(line)?.expect("well formed") {
            Instruction::Interact(Interaction::Mouse(
                Mouse::Click { button, target: Some(Target::Id(id)) } | Mouse::Press { button, target: Some(Target::Id(id)) },
            )) => Some((id, button)),
            Instruction::Interact(Interaction::Mouse(Mouse::Move(Target::Id(id)))) => Some((id, iced::mouse::Button::Left)),
            other => panic!("{other}"),
        }
    }

    #[test]
    fn a_named_target_is_kind_colon_name_with_an_ordinal_and_an_edge() {
        use iced::mouse::Button::{Left, Right};
        assert_eq!(id_of(r#"click tile "Nose cone""#), Some(("tile:Nose cone".into(), Left)));
        assert_eq!(id_of(r#"press lane "Fin set""#), Some(("lane:Fin set".into(), Left)));
        assert_eq!(id_of(r#"click right lane "Body tube" 2"#), Some(("lane:Body tube#2".into(), Right)));
        assert_eq!(id_of(r#"move lane "Body tube" aft"#), Some(("lane:Body tube:aft".into(), Left)));
        assert_eq!(id_of(r#"click lane "Body tube" 3 fore"#), Some(("lane:Body tube#3:fore".into(), Left)));
        assert_eq!(id_of(r#"click rail "Fins & guides""#), Some(("rail:Fins & guides".into(), Left)));
        assert_eq!(id_of(r#"click lane "Body tube" 1"#), Some(("lane:Body tube".into(), Left)));
    }

    #[test]
    fn other_lines_are_left_to_iced_and_a_bad_named_line_is_an_error() {
        for line in [r#"click "Tile""#, "click (1, 2)", "click #shell-view", r#"click right(1, 2)"#, r#"type "tile x""#, "screenshot lane.png"] {
            assert!(named_target(line).is_none(), "{line}");
        }
        assert!(Instruction::parse("click #shell-view").is_ok());
        for line in ["click tile Nose", r#"click lane "Body tube" soon"#, r#"click lane "Body tube" 0"#] {
            assert!(matches!(named_target(line), Some(Err(_))), "{line}");
        }
    }
}
