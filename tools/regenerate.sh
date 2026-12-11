#!/usr/bin/env bash
# Regenerates every output of the validation after a model change, each once and in dependency order:
#   1. the aero calibration (training only), 2. the level 3 dispersion bands, 3. one scorecard run that writes scorecard.json, docs/validation.md,
#   the local flights and the regression baseline, 4. the accuracy tables, 5. the RASAero II head-to-head rows and docs/rasaero-head-to-head.md tables
#   (when the RASAero II tables of the registry are in $RASAERO_REG, default /tmp/reg), with the gate check against the rows committed before.
# Needs BOWSHOCK_RASP_ENG for the flights that use the owner's RASP file.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"
REG="${RASAERO_REG:-/tmp/reg}"
cargo build -q --release -p bowshock-sim --example scorecard
SC="$ROOT/target/release/examples/scorecard"
BOWSHOCK_NEW_CALIBRATION_VERSION=1 "$SC" --calibrate | tail -1
"$SC" --level3 | tail -1
"$SC" --write-baseline | grep -E "^  (CNa|Xcp_cal|CD |flights  (holdout|training) (35|21) flights: apogee)|scorecard took"
python3 tools/flight-comparison/update_accuracy_tables.py
if [[ -d "$REG/aero" ]]; then
  ROWS=tools/compare-rasaero/registry/data/rows.json
  git show HEAD:"$ROWS" > "$REG/rows.committed.json"
  python3 tools/compare-rasaero/registry/score.py "$REG" > "$REG/h2h.md"
  cp "$REG/rows.json" "$ROWS"
  sed -n '/## Totals/,/## By/p' "$REG/h2h.md" | sed '$d'
  python3 - "$REG/rows.committed.json" "$ROWS" <<'EOF'
import json, sys, collections
def agg(path):
    g = collections.defaultdict(lambda: [0.0, 0.0, 0])
    for r in json.load(open(path)):
        x = g[(r['config'], r['q'])]; x[0] += r['eb']; x[1] += r['er']; x[2] += 1
    return {k: (a / n, b / n) for k, (a, b, n) in g.items()}
was, now = agg(sys.argv[1]), agg(sys.argv[2])
for k in sorted(was):
    if k in now:
        tol = 0.02 if k[1] == 'Xcp_cal' else 0.01
        if now[k][0] > max(was[k][0], was[k][1] + tol) + 1e-9:
            print(f'GATE: {k[0]} {k[1]} was {was[k][0]:.4f} now {now[k][0]:.4f} RASAero II {was[k][1]:.4f}')
print('gate check done')
EOF
fi
