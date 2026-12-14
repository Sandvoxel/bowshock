//! Repository chores, run as `cargo xtask <command>`. The changelog is kept as fragments in `changelog.d/`, folded into
//! `CHANGELOG.md` at release (format in `changelog.d/README.md`).

use std::collections::BTreeMap;
use std::fs;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde::Deserialize;

mod accuracy;
mod regenerate;
mod shots;
mod update;

const USAGE: &str =
    "usage: cargo xtask changelog new [--category C] [--area A] [--slug S] [--entry TEXT]   write changelog.d/<slug>.md (asks for what is missing)
       cargo xtask changelog preview [slug]                                              print the unreleased section (or one fragment) as it will appear
       cargo xtask changelog check                                                       validate every fragment (CI)
       cargo xtask changelog release <version> [--date YYYY-MM-DD]                       fold the fragments into CHANGELOG.md and delete them
       cargo xtask changelog notes <version>                                             print that release's section of CHANGELOG.md (the GitHub release body)
       cargo xtask docs-shots [name…]                                                    regenerate the guide's screenshots (crates/bowshock/scripts/docs/*.drive) into guide/src/images
       cargo xtask accuracy-tables [--check]                                             rewrite the generated tables of docs/accuracy.md from docs/validation.md (--check: fail if out of date)
       cargo xtask regenerate                                                            one scorecard run (docs/validation.md, baseline), then the accuracy tables
       cargo xtask update-keygen                                                         print a fresh Ed25519 keypair for signing update manifests
       cargo xtask update-manifest <version> <dist-dir> [--key-env UPDATE_SIGNING_KEY]   write latest.json (and latest.json.sig when the key env var is set)";

/// The changelog's top-level sections, in the order they appear: `(key in the front matter, heading)`.
const CATEGORIES: &[(&str, &str)] = &[
    ("major", "Major changes"),
    ("added", "Added"),
    ("changes", "Changes"),
    ("accuracy", "Accuracy"),
    ("bug-fixes", "Bug fixes"),
    ("performance", "Performance"),
    ("packaging", "Packaging"),
    ("documentation", "Documentation"),
    ("internal", "Internal"),
];

/// The parts of Bowshock a change can belong to, in the order they appear under a category: `(key, heading)`.
const AREAS: &[(&str, &str)] = &[
    ("general", "General"),
    ("build", "Build"),
    ("simulate", "Simulate"),
    ("analyze", "Analyze"),
    ("aero", "Aerodynamics"),
    ("flight", "Flight simulation"),
    ("motors", "Motors"),
    ("files", "Files and import/export"),
    ("cfd", "CFD"),
    ("installers", "Installers"),
];

const REPO: &str = "https://github.com/Sandvoxel/bowshock";
const UNRELEASED: &str = "## [Unreleased](changelog.d/)";

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum OneOrMany<T> {
    One(T),
    Many(Vec<T>),
}

impl<T: Clone> OneOrMany<T> {
    fn to_vec(&self) -> Vec<T> {
        match self {
            OneOrMany::One(v) => vec![v.clone()],
            OneOrMany::Many(v) => v.clone(),
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Front {
    category: String,
    area: Option<String>,
    pr: Option<OneOrMany<u64>>,
    author: Option<OneOrMany<String>>,
}

/// One parsed fragment.
#[derive(Debug)]
struct Fragment {
    slug: String,
    category: usize,
    area: Option<usize>,
    prs: Vec<u64>,
    authors: Vec<String>,
    entry: String,
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn dir() -> PathBuf {
    root().join("changelog.d")
}

/// Parses `text` (the contents of `<slug>.md`), or says what is wrong with it.
fn parse(slug: &str, text: &str) -> Result<Fragment, String> {
    let text = text.replace("\r\n", "\n");
    let rest = text.strip_prefix("+++\n").ok_or("does not start with a `+++` line")?;
    let end = rest.find("\n+++\n").ok_or("front matter is not closed by a `+++` line")?;
    let front: Front = toml::from_str(&rest[..end]).map_err(|e| format!("front matter: {e}"))?;
    let entry = rest[end + 5..].trim().to_string();
    let category = CATEGORIES.iter().position(|c| c.0 == front.category).ok_or_else(|| format!("unknown category `{}`", front.category))?;
    let area = match (&front.area, front.category.as_str()) {
        (None, "major") => None,
        (Some(_), "major") => return Err("a `major` entry has no `area`".into()),
        (None, _) => return Err("`area` is required".into()),
        (Some(a), _) => Some(AREAS.iter().position(|x| x.0 == a).ok_or_else(|| format!("unknown area `{a}`"))?),
    };
    if entry.is_empty() {
        return Err("the entry is empty".into());
    }
    if front.category == "major" && !entry.starts_with("#### ") {
        return Err("a `major` entry starts with a `#### ` heading".into());
    }
    if front.category != "major" && entry.starts_with("- ") {
        return Err("do not start the entry with a list bullet: the tool adds it".into());
    }
    Ok(Fragment {
        slug: slug.to_string(),
        category,
        area,
        prs: front.pr.map(|p| p.to_vec()).unwrap_or_default(),
        authors: front.author.map(|a| a.to_vec()).unwrap_or_default(),
        entry,
    })
}

/// Every fragment of `changelog.d/` (not its README), sorted by slug; the errors of the ones that do not parse.
fn load() -> (Vec<Fragment>, Vec<String>) {
    let mut paths: Vec<PathBuf> = fs::read_dir(dir()).map(|d| d.filter_map(|e| e.ok().map(|e| e.path())).collect()).unwrap_or_default();
    paths.retain(|p| p.extension().is_some_and(|e| e == "md") && p.file_name().is_some_and(|n| n != "README.md"));
    paths.sort();
    let (mut ok, mut errors) = (Vec::new(), Vec::new());
    for p in paths {
        let slug = p.file_stem().unwrap().to_string_lossy().to_string();
        match fs::read_to_string(&p).map_err(|e| e.to_string()).and_then(|t| parse(&slug, &t)) {
            Ok(f) => ok.push(f),
            Err(e) => errors.push(format!("changelog.d/{slug}.md: {e}")),
        }
    }
    (ok, errors)
}

/// ` By @a in [#1](…).`: the credit line of an entry, empty when it names neither.
fn credit(f: &Fragment) -> String {
    let who: Vec<String> = f.authors.iter().map(|a| format!("@{a}")).collect();
    let prs: Vec<String> = f.prs.iter().map(|n| format!("[#{n}]({REPO}/pull/{n})")).collect();
    match (who.is_empty(), prs.is_empty()) {
        (true, true) => String::new(),
        (false, true) => format!("By {}.", who.join(", ")),
        (true, false) => format!("In {}.", prs.join(", ")),
        (false, false) => format!("By {} in {}.", who.join(", "), prs.join(", ")),
    }
}

/// The Markdown of a set of fragments under `heading` (a `## …` line).
fn render(heading: &str, fragments: &[Fragment]) -> String {
    let mut out = format!("{heading}\n");
    let mut by_category: BTreeMap<usize, BTreeMap<Option<usize>, Vec<&Fragment>>> = BTreeMap::new();
    for f in fragments {
        by_category.entry(f.category).or_default().entry(f.area).or_default().push(f);
    }
    for (category, areas) in by_category {
        out.push_str(&format!("\n### {}\n", CATEGORIES[category].1));
        for (area, list) in areas {
            if let Some(a) = area {
                out.push_str(&format!("\n#### {}\n\n", AREAS[a].1));
            }
            for f in list {
                let credit = credit(f);
                if area.is_none() {
                    // a major change: its own `####` heading and paragraphs, the credit as a last paragraph
                    out.push_str(&format!("\n{}\n", f.entry));
                    if !credit.is_empty() {
                        out.push_str(&format!("\n{credit}\n"));
                    }
                } else {
                    let mut lines = f.entry.lines();
                    let first = lines.next().unwrap_or_default();
                    let more: Vec<String> = lines.map(|l| if l.is_empty() { String::new() } else { format!("  {l}") }).collect();
                    let sep = if credit.is_empty() { "" } else { " " };
                    if more.is_empty() {
                        out.push_str(&format!("- {first}{sep}{credit}\n"));
                    } else {
                        out.push_str(&format!("- {first}\n{}\n", more.join("\n")));
                        if !credit.is_empty() {
                            out.push_str(&format!("\n  {credit}\n"));
                        }
                    }
                }
            }
        }
    }
    out
}

/// Today's date (UTC) as `YYYY-MM-DD`.
fn today() -> String {
    let days = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() / 86_400).unwrap_or(0) as i64;
    // civil date from days since 1970-01-01 (Howard Hinnant's algorithm)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

/// The version argument of `command` without its `v`: `MAJOR.MINOR.PATCH` with an optional `-pre.release`, so a flag such as `--help`
/// is refused before anything is written.
fn version_arg(arg: Option<&String>, command: &str) -> Result<String, String> {
    let usage = || format!("{command} needs a version, such as 0.1.0 or 0.2.0-beta.1");
    let version = arg.ok_or_else(usage)?.trim_start_matches('v');
    let (core, pre) = version.split_once('-').map_or((version, None), |(c, p)| (c, Some(p)));
    let numbers: Vec<&str> = core.split('.').collect();
    let core_ok = numbers.len() == 3 && numbers.iter().all(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
    let pre_ok = pre.is_none_or(|p| p.split('.').all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_alphanumeric())));
    if core_ok && pre_ok {
        Ok(version.to_string())
    } else {
        Err(format!("`{version}` is not a version: {}", usage()))
    }
}

/// The value of `--name` in `args`, removed from it.
fn take(args: &mut Vec<String>, name: &str) -> Option<String> {
    let i = args.iter().position(|a| a == name)?;
    if i + 1 >= args.len() {
        return None;
    }
    let v = args.remove(i + 1);
    args.remove(i);
    Some(v)
}

fn ask(prompt: &str, choices: &[(&str, &str)]) -> io::Result<String> {
    if !choices.is_empty() {
        let keys: Vec<&str> = choices.iter().map(|c| c.0).collect();
        println!("{prompt} ({})", keys.join(", "));
    } else {
        println!("{prompt}");
    }
    print!("> ");
    io::stdout().flush()?;
    let mut line = String::new();
    io::stdin().lock().read_line(&mut line)?;
    Ok(line.trim().to_string())
}

fn new(mut args: Vec<String>) -> Result<(), String> {
    let io = |e: io::Error| e.to_string();
    let category = match take(&mut args, "--category") {
        Some(c) => c,
        None => ask("Category", CATEGORIES).map_err(io)?,
    };
    let area = if category == "major" {
        None
    } else {
        Some(match take(&mut args, "--area") {
            Some(a) => a,
            None => ask("Area", AREAS).map_err(io)?,
        })
    };
    let slug = match take(&mut args, "--slug") {
        Some(s) => s,
        None => ask("Slug (file name: lowercase letters, digits and dashes)", &[]).map_err(io)?,
    };
    if slug.is_empty() || !slug.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') {
        return Err(format!("slug `{slug}`: use lowercase letters, digits and dashes"));
    }
    let entry = match take(&mut args, "--entry") {
        Some(e) => e,
        None => ask("Entry (one line; edit the file for more)", &[]).map_err(io)?,
    };
    if let Some(extra) = args.first() {
        return Err(format!("unexpected argument `{extra}`"));
    }
    let entry = if category == "major" && !entry.starts_with("#### ") { format!("#### {entry}") } else { entry };
    let front = match &area {
        Some(a) => format!("+++\ncategory = \"{category}\"\narea = \"{a}\"\n+++\n\n{entry}\n"),
        None => format!("+++\ncategory = \"{category}\"\n+++\n\n{entry}\n"),
    };
    parse(&slug, &front)?;
    let path = dir().join(format!("{slug}.md"));
    if path.exists() {
        return Err(format!("{} exists: pick another slug", path.display()));
    }
    fs::write(&path, front).map_err(io)?;
    println!("wrote changelog.d/{slug}.md");
    Ok(())
}

fn changelog(mut args: Vec<String>) -> Result<(), String> {
    if args.is_empty() {
        return Err(USAGE.into());
    }
    let command = args.remove(0);
    match command.as_str() {
        "new" => new(args),
        "check" => {
            let (ok, errors) = load();
            if errors.is_empty() {
                println!("{} changelog fragment(s) are valid", ok.len());
                Ok(())
            } else {
                Err(errors.join("\n"))
            }
        }
        "preview" => {
            let (ok, errors) = load();
            if !errors.is_empty() {
                return Err(errors.join("\n"));
            }
            let picked: Vec<Fragment> = match args.first() {
                Some(slug) => {
                    let one: Vec<Fragment> = ok.into_iter().filter(|f| &f.slug == slug).collect();
                    if one.is_empty() {
                        return Err(format!("no fragment changelog.d/{slug}.md"));
                    }
                    one
                }
                None => ok,
            };
            print!("{}", render("## Unreleased", &picked));
            Ok(())
        }
        "release" => {
            let date = take(&mut args, "--date").unwrap_or_else(today);
            let version = version_arg(args.first(), "release")?;
            let (ok, errors) = load();
            if !errors.is_empty() {
                return Err(errors.join("\n"));
            }
            if ok.is_empty() {
                return Err("no fragments in changelog.d/: nothing to release".into());
            }
            let path = root().join("CHANGELOG.md");
            let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            let at = text.find(UNRELEASED).ok_or_else(|| format!("CHANGELOG.md has no `{UNRELEASED}` line"))? + UNRELEASED.len();
            let section = render(&format!("## v{version} ({date})"), &ok);
            let rest = text[at..].trim_start_matches('\n');
            let out = if rest.is_empty() { format!("{}\n\n{section}", &text[..at]) } else { format!("{}\n\n{section}\n{rest}", &text[..at]) };
            fs::write(&path, out).map_err(|e| e.to_string())?;
            for f in &ok {
                fs::remove_file(dir().join(format!("{}.md", f.slug))).map_err(|e| e.to_string())?;
            }
            println!("released v{version} ({date}): {} fragment(s) folded into CHANGELOG.md", ok.len());
            Ok(())
        }
        "notes" => {
            let version = version_arg(args.first(), "notes")?;
            let path = root().join("CHANGELOG.md");
            let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            let notes = release_notes(&text, &version)
                .ok_or_else(|| format!("CHANGELOG.md has no `## v{version} ` section: run `cargo xtask changelog release {version}` first"))?;
            println!("{notes}");
            Ok(())
        }
        other => Err(format!("unknown changelog command `{other}`\n{USAGE}")),
    }
}

/// The body of the `## v<version> (<date>)` section of a changelog: everything after its heading line up to the next `## ` heading, trimmed;
/// `None` when there is no such section or it is empty.
fn release_notes<'a>(changelog: &'a str, version: &str) -> Option<&'a str> {
    let heading = format!("## v{version} ");
    let at = if changelog.starts_with(&heading) { 0 } else { changelog.find(&format!("\n{heading}"))? + 1 };
    let body = &changelog[at..];
    let body = &body[body.find('\n').unwrap_or(body.len())..];
    let notes = body[..body.find("\n## ").unwrap_or(body.len())].trim();
    (!notes.is_empty()).then_some(notes)
}

fn main() -> ExitCode {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("changelog") => {
            args.remove(0);
            changelog(args)
        }
        Some("docs-shots") => shots::run(&args[1..]),
        Some("accuracy-tables") => accuracy::run(&args[1..]),
        Some("regenerate") if args.len() == 1 => regenerate::run(),
        Some("update-keygen") if args.len() == 1 => update::keygen(),
        Some("update-manifest") => update::manifest(args[1..].to_vec()),
        _ => Err(USAGE.into()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fragment_renders_under_its_category_and_area() {
        let f = parse("x", "+++\ncategory = \"bug-fixes\"\narea = \"simulate\"\npr = 12\nauthor = \"someone\"\n+++\n\nFixed the thing.\n").unwrap();
        let out = render("## v1.0.0 (2026-01-01)", &[f]);
        assert_eq!(out, "## v1.0.0 (2026-01-01)\n\n### Bug fixes\n\n#### Simulate\n\n- Fixed the thing. By @someone in [#12](https://github.com/Sandvoxel/bowshock/pull/12).\n");
    }

    #[test]
    fn categories_and_areas_come_out_in_their_declared_order() {
        let a = parse("a", "+++\ncategory = \"bug-fixes\"\narea = \"build\"\n+++\nB\n").unwrap();
        let b = parse("b", "+++\ncategory = \"added\"\narea = \"simulate\"\n+++\nS\n").unwrap();
        let c = parse("c", "+++\ncategory = \"added\"\narea = \"build\"\n+++\nA\n").unwrap();
        let out = render("## x", &[a, b, c]);
        let pos = |s: &str| out.find(s).unwrap();
        assert!(pos("### Added") < pos("### Bug fixes"));
        assert!(pos("- A") < pos("- S"), "Build before Simulate under Added: {out}");
    }

    #[test]
    fn bad_fragments_are_rejected_with_the_reason() {
        assert!(parse("x", "category = \"added\"\n").unwrap_err().contains("+++"));
        assert!(parse("x", "+++\ncategory = \"nope\"\narea = \"build\"\n+++\nX\n").unwrap_err().contains("unknown category"));
        assert!(parse("x", "+++\ncategory = \"added\"\n+++\nX\n").unwrap_err().contains("`area` is required"));
        assert!(parse("x", "+++\ncategory = \"major\"\n+++\nNo heading\n").unwrap_err().contains("####"));
        assert!(parse("x", "+++\ncategory = \"added\"\narea = \"build\"\n+++\n- bullet\n").unwrap_err().contains("bullet"));
        assert!(parse("x", "+++\ncategory = \"added\"\narea = \"build\"\ntypo = 1\n+++\nX\n").unwrap_err().contains("front matter"));
    }

    #[test]
    fn a_major_change_keeps_its_heading_and_paragraphs() {
        let f = parse("m", "+++\ncategory = \"major\"\n+++\n\n#### Files are v2\n\nOld files still open.\n").unwrap();
        let out = render("## x", &[f]);
        assert!(out.contains("### Major changes\n\n#### Files are v2\n\nOld files still open.\n"), "{out}");
    }

    #[test]
    fn the_civil_date_is_well_formed() {
        let d = today();
        assert_eq!(d.len(), 10);
        assert_eq!(&d[4..5], "-");
    }

    #[test]
    fn the_release_notes_are_that_versions_section_alone() {
        let log =
            "# Change Log\n\n## [Unreleased](changelog.d/)\n\n## v0.2.0 (2027-01-01)\n\n### Added\n\n- Two.\n\n## v0.1.0 (2026-12-11)\n\n### Added\n\n- One.\n";
        assert_eq!(release_notes(log, "0.2.0"), Some("### Added\n\n- Two."));
        assert_eq!(release_notes(log, "0.1.0"), Some("### Added\n\n- One."));
        assert_eq!(release_notes(log, "0.1"), None, "a version is matched whole, not by prefix");
        assert_eq!(release_notes(log, "0.3.0"), None);
    }
}
