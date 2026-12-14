//! Per-OS installation and relaunch for a verified update artifact.

use std::path::Path;
use std::process::{Command, Stdio};

/// Launches the verified installer or detached replacement helper; caller should exit immediately on `Ok(())`.
pub fn launch_installer(staged: &Path) -> Result<(), String> {
    launch_os(staged)
}

#[cfg(target_os = "windows")]
fn launch_os(staged: &Path) -> Result<(), String> {
    Command::new(staged)
        .arg("/S")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Could not start installer {}: {e}", staged.display()))
}

#[cfg(target_os = "macos")]
fn launch_os(staged: &Path) -> Result<(), String> {
    use std::fs;

    let exe = std::env::current_exe().map_err(|e| format!("Could not locate current executable: {e}"))?;
    let app_path = exe
        .ancestors()
        .find(|p| p.extension().and_then(|e| e.to_str()) == Some("app") && p.is_dir())
        .map(Path::to_path_buf)
        .ok_or_else(|| "Auto-update only replaces an installed .app bundle. Download the release from GitHub instead.".to_string())?;
    let app_parent = app_path.parent().ok_or_else(|| "Could not determine .app parent folder.".to_string())?;

    let pid = std::process::id();
    let probe = app_parent.join(format!(".bowshock-update-probe-{pid}"));
    fs::File::create(&probe).map_err(|e| format!("Cannot replace {}: folder is not writable ({e}).", app_path.display()))?;
    let _ = fs::remove_file(&probe);

    let extract_dir = std::env::temp_dir().join(format!("bowshock-update-extract-{pid}"));
    let _ = fs::remove_dir_all(&extract_dir);
    fs::create_dir_all(&extract_dir).map_err(|e| format!("Could not create temp directory: {e}"))?;

    let tar = Command::new("tar").arg("-xzf").arg(staged).arg("-C").arg(&extract_dir).output().map_err(|e| {
        let _ = fs::remove_dir_all(&extract_dir);
        format!("Could not run tar: {e}")
    })?;
    if !tar.status.success() {
        let _ = fs::remove_dir_all(&extract_dir);
        let stderr = String::from_utf8_lossy(&tar.stderr);
        return Err(format!("Could not extract update archive: {}", stderr.trim()));
    }

    let new_app = fs::read_dir(&extract_dir)
        .map_err(|e| format!("Could not read extracted archive: {e}"))?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .find(|p| p.extension().and_then(|e| e.to_str()) == Some("app") && p.is_dir())
        .ok_or_else(|| {
            let _ = fs::remove_dir_all(&extract_dir);
            "Update archive did not contain a .app bundle.".to_string()
        })?;
    let _ = fs::remove_file(staged);

    let backup = app_parent.join(format!(".bowshock-old-{pid}.app"));
    let script = r#"pid="$1"; dst="$2"; src="$3"; bak="$4"; tmp="$5"
i=0
while kill -0 "$pid" 2>/dev/null && [ "$i" -lt 200 ]; do
  sleep 0.1
  i=$((i + 1))
done
rm -rf "$bak"
if mv "$dst" "$bak"; then
  if mv "$src" "$dst"; then
    rm -rf "$bak" "$tmp"
    open -a "$dst"
  else
    mv "$bak" "$dst"
    rm -rf "$tmp"
  fi
fi"#;

    Command::new("/bin/sh")
        .arg("-c")
        .arg(script)
        .arg("_")
        .arg(pid.to_string())
        .arg(&app_path)
        .arg(&new_app)
        .arg(&backup)
        .arg(&extract_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| {
            let _ = fs::remove_dir_all(&extract_dir);
            format!("Could not launch update helper: {e}")
        })
}

#[cfg(target_os = "linux")]
fn launch_os(staged: &Path) -> Result<(), String> {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    let exe = std::env::current_exe().map_err(|e| format!("Could not locate current executable: {e}"))?;
    let exe_dir = exe.parent().ok_or_else(|| "Could not determine executable folder.".to_string())?;
    let pid = std::process::id();

    let staged_bin = exe_dir.join(format!(".bowshock-update-{pid}"));
    fs::File::create(&staged_bin)
        .map_err(|e| format!("Cannot auto-update {}: folder is not writable ({e}). Download the release from GitHub instead.", exe.display()))?;

    let extract_dir = std::env::temp_dir().join(format!("bowshock-update-extract-{pid}"));
    let _ = fs::remove_dir_all(&extract_dir);
    if let Err(e) = fs::create_dir_all(&extract_dir) {
        let _ = fs::remove_file(&staged_bin);
        return Err(format!("Could not create temp directory: {e}"));
    }

    let tar = Command::new("tar").arg("-xzf").arg(staged).arg("-C").arg(&extract_dir).output().map_err(|e| {
        let _ = fs::remove_file(&staged_bin);
        let _ = fs::remove_dir_all(&extract_dir);
        format!("Could not run tar: {e}")
    })?;
    if !tar.status.success() {
        let _ = fs::remove_file(&staged_bin);
        let _ = fs::remove_dir_all(&extract_dir);
        let stderr = String::from_utf8_lossy(&tar.stderr);
        return Err(format!("Could not extract update archive: {}", stderr.trim()));
    }

    let extracted = extract_dir.join("bowshock");
    if !extracted.is_file() {
        let _ = fs::remove_file(&staged_bin);
        let _ = fs::remove_dir_all(&extract_dir);
        return Err("Update archive did not contain the bowshock binary.".to_string());
    }

    if let Err(e) = fs::copy(&extracted, &staged_bin).and_then(|_| fs::set_permissions(&staged_bin, fs::Permissions::from_mode(0o755))) {
        let _ = fs::remove_file(&staged_bin);
        let _ = fs::remove_dir_all(&extract_dir);
        return Err(format!("Could not stage updated binary: {e}"));
    }
    let _ = fs::remove_dir_all(&extract_dir);
    let _ = fs::remove_file(staged);

    let script = r#"pid="$1"; src="$2"; dst="$3"
i=0
while kill -0 "$pid" 2>/dev/null && [ "$i" -lt 200 ]; do
  sleep 0.1
  i=$((i + 1))
done
if mv -f "$src" "$dst"; then
  exec "$dst"
else
  rm -f "$src"
fi"#;

    Command::new("/bin/sh")
        .arg("-c")
        .arg(script)
        .arg("_")
        .arg(pid.to_string())
        .arg(&staged_bin)
        .arg(&exe)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| {
            let _ = fs::remove_file(&staged_bin);
            format!("Could not launch update helper: {e}")
        })
}

#[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
fn launch_os(_staged: &Path) -> Result<(), String> {
    Err("Automatic updates are not supported on this platform.".to_string())
}
