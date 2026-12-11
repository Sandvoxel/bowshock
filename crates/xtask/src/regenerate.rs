//! `cargo xtask regenerate`: one scorecard run (writes `docs/validation.md` and the baseline), then the accuracy tables.
//! Calibration and level 3 need private tooling and are not included.

use std::process::Command;

pub fn run() -> Result<(), String> {
    let root = crate::root();
    let status = Command::new("cargo")
        .args(["run", "-q", "--release", "-p", "bowshock-sim", "--example", "scorecard", "--", "--write-baseline"])
        .current_dir(&root)
        .status()
        .map_err(|e| format!("cargo: {e}"))?;
    if !status.success() {
        return Err("the scorecard run failed".into());
    }
    crate::accuracy::run(&[])
}
