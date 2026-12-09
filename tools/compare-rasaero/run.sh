#!/usr/bin/env bash
# Compares Bowshock's aerodynamics with RASAero II's on the rockets of the OpenRocket comparison (see docs/rasaero-comparison.md).
#
#   tools/compare-rasaero/run.sh [workdir]      # default workdir: /tmp/bowshock-rasaero
#
# 1. prepare.sh: the same .ork files, copied, and OpenRocket's own numbers for them (tools/openrocket-harness; reused when already there),
# 2. `compare_rasaero export`: each rocket through the importer and bowshock_model::cdx1 to <workdir>/cdx1/<name>.CDX1; the rockets RASAero II cannot
#    represent (pods, tube fins) are skipped and listed in <workdir>/export.md,
# 3. drive.sh: RASAero II (CrossOver bottle `RASAero`, already running) is driven through the GUI to write <workdir>/csv/<name>.csv. IT MOVES THE REAL MOUSE
#    for about half a minute per rocket: leave the computer alone while it runs (it announces itself aloud). Set SKIP_RASAERO=1 to reuse the CSVs there,
# 4. `compare_rasaero compare`: the Markdown in <workdir>/comparison.md,
# 5. WRITE_DOCS=1: tools/flight-comparison/update_rasaero_doc.py rewrites the tables of docs/rasaero-comparison.md and docs/rasaero-comparison-tables.md from it
#    (the prose of the page quotes numbers from those tables: read it after a run).
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
WORK="${1:-/tmp/bowshock-rasaero}"
"$ROOT/tools/compare-rasaero/prepare.sh" "$WORK" >/dev/null
cd "$ROOT"
cargo build -q --release -p bowshock-sim --example compare_rasaero
BIN="$ROOT/target/release/examples/compare_rasaero"
ARGS=()
for f in "$WORK"/rockets/*.ork; do ARGS+=("$(basename "$f" .ork)=$f"); done
"$BIN" export "$WORK" "${ARGS[@]}" | tee "$WORK/export.md"
if [ "${SKIP_RASAERO:-0}" != 1 ]; then
  "$ROOT/tools/compare-rasaero/drive.sh" "$WORK" --force
fi
"$BIN" compare "$WORK" "${ARGS[@]}" | tee "$WORK/comparison.md"
if [ "${WRITE_DOCS:-0}" = 1 ]; then python3 "$ROOT/tools/flight-comparison/update_rasaero_doc.py" "$WORK/comparison.md"; fi
