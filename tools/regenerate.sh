#!/usr/bin/env bash
# Regenerates every output of the validation after a model change, each once and in dependency order:
#   1. the aero calibration (training only), 2. the level 3 dispersion bands, 3. one scorecard run that writes scorecard.json, docs/validation.md,
#   the local flights and the regression baseline, 4. the accuracy tables.
# Needs BOWSHOCK_RASP_ENG for the flights that use the owner's RASP file.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"
cargo build -q --release -p bowshock-sim --example scorecard
SC="$ROOT/target/release/examples/scorecard"
BOWSHOCK_NEW_CALIBRATION_VERSION=1 "$SC" --calibrate | tail -1
"$SC" --level3 | tail -1
"$SC" --write-baseline | grep -E "^  (CNa|Xcp_cal|CD |flights  (holdout|training) (35|21) flights: apogee)|scorecard took"
python3 tools/accuracy-tables.py
