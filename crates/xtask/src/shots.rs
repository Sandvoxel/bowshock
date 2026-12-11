//! `cargo xtask docs-shots [name…]`: regenerates the guide's screenshots. Runs every `crates/bowshock/scripts/docs/*.drive` (or the named ones)
//! headless with the wgpu renderer (which draws the 3D viewport, unlike tiny-skia) and writes the PNGs into `guide/src/images/`, scaled to
//! 1600 px wide. A script's `# env: VAR=value ...` line sets its environment (an example: `BOWSHOCK_EXAMPLE=<id>`). Settings, the assemblies
//! library, crash recovery and the undo history go to a scratch folder, so the run never reads or writes yours and every run starts from the
//! defaults.

use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};

use image::imageops::FilterType;

const WIDTH: u32 = 1600;

/// The `VAR=value` words of the first `# env:` line of a drive script.
fn script_env(script: &str) -> Vec<(String, String)> {
    let line = script.lines().find_map(|l| l.strip_prefix("# env:")).unwrap_or_default();
    line.split_whitespace().filter_map(|w| w.split_once('=')).map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

pub fn run(names: &[String]) -> Result<(), String> {
    let root = crate::root();
    let status = Command::new("cargo").args(["build", "-q", "--release", "-p", "bowshock"]).current_dir(&root).status().map_err(|e| format!("cargo: {e}"))?;
    if !status.success() {
        return Err("cargo build --release -p bowshock failed".into());
    }
    let scratch = std::env::temp_dir().join(format!("bowshock-docs-shots-{}", std::process::id()));
    let out = root.join("guide/src/images");
    fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;
    let scripts_dir = root.join("crates/bowshock/scripts/docs");
    let names: Vec<String> = if names.is_empty() {
        let mut all: Vec<String> = fs::read_dir(&scripts_dir)
            .map_err(|e| format!("{}: {e}", scripts_dir.display()))?
            .filter_map(|e| e.ok()?.path().file_name()?.to_str()?.strip_suffix(".drive").map(str::to_string))
            .collect();
        all.sort();
        all
    } else {
        names.to_vec()
    };
    let result = names.iter().try_for_each(|name| shoot(&root, &scratch, &out, name));
    let _ = fs::remove_dir_all(&scratch);
    result
}

fn shoot(root: &Path, scratch: &Path, out: &Path, name: &str) -> Result<(), String> {
    let script = root.join(format!("crates/bowshock/scripts/docs/{name}.drive"));
    let text = fs::read_to_string(&script).map_err(|e| format!("{}: {e}", script.display()))?;
    let dir = scratch.join(name);
    let _ = fs::remove_dir_all(&dir);
    let shots = dir.join("shots");
    fs::create_dir_all(&shots).map_err(|e| format!("{}: {e}", shots.display()))?;
    let status = Command::new(root.join("target/release/bowshock"))
        .current_dir(root)
        .envs(script_env(&text))
        .env("BOWSHOCK_SETTINGS_FILE", dir.join("settings.json"))
        .env("BOWSHOCK_ASSEMBLIES_DIR", dir.join("asm"))
        .env("BOWSHOCK_RECOVERY_DIR", dir.join("rec"))
        .env("BOWSHOCK_HISTORY_DIR", dir.join("hist"))
        .env("BOWSHOCK_RECENT_FILE", dir.join("recent.txt"))
        .env("BOWSHOCK_SITES_FILE", dir.join("sites.toml"))
        .env("ICED_TEST_BACKEND", "wgpu")
        .args(["drive", "--example"])
        .arg(&script)
        .arg(&shots)
        .stdout(Stdio::null())
        .status()
        .map_err(|e| format!("bowshock drive {name}: {e}"))?;
    if !status.success() {
        return Err(format!("bowshock drive {name} failed ({status})"));
    }
    let mut pngs: Vec<_> = fs::read_dir(&shots)
        .map_err(|e| format!("{}: {e}", shots.display()))?
        .filter_map(|e| Some(e.ok()?.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "png"))
        .collect();
    pngs.sort();
    for png in pngs {
        let file = png.file_name().ok_or("a screenshot has no name")?;
        let img = image::open(&png).map_err(|e| format!("{}: {e}", png.display()))?;
        let height = (u64::from(img.height()) * u64::from(WIDTH)).div_ceil(u64::from(img.width()).max(1)) as u32;
        let scaled = if img.width() == WIDTH { img } else { img.resize_exact(WIDTH, height.max(1), FilterType::Lanczos3) };
        let dest = out.join(file);
        scaled.save(&dest).map_err(|e| format!("{}: {e}", dest.display()))?;
        println!("guide/src/images/{}", file.to_string_lossy());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_env_line_gives_variables() {
        let env = script_env("# a title\n# env: BOWSHOCK_EXAMPLE=hpr  X=1\nstep\n");
        assert_eq!(env, [("BOWSHOCK_EXAMPLE".to_string(), "hpr".to_string()), ("X".to_string(), "1".to_string())]);
        assert!(script_env("step\n").is_empty());
    }
}
