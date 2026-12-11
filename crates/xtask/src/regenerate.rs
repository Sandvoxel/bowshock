//! `cargo xtask regenerate`: the public steps of regenerating the validation outputs after a model change: one scorecard run (which writes
//! `docs/validation.md` and the regression baseline), then the accuracy tables of `docs/accuracy.md`. The calibration and level 3 steps need
//! private validation tooling and data and are not part of this command.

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
