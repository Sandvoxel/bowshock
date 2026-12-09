#!/usr/bin/env bash
# Like-for-like flight comparison: measured / OpenRocket / RASAero II / Bowshock for the validation flights (see crates/bowshock-sim/examples/flight_comparison.rs).
#
#   tools/flight-comparison/run.sh [workdir]        # default workdir: ${TMPDIR:-/tmp}/bowshock-flights
#
# 1. runs the OpenRocket harness (tools/openrocket-harness) on the seven .ork files of the `ork` flight fixtures, once with the stored simulation's own conditions and
#    once more with the flight's own day (`flight_comparison harness-site`): output in <workdir>/ref/,
# 2. `flight_comparison table`      -> <workdir>/table.md      inputs, apogees against the measurements, walk from the fixture to the like-for-like run,
# 3. `flight_comparison decompose`  -> <workdir>/decompose.md  Cd against Mach and the apogee carried by each drag term,
# 4. `flight_comparison implied`   -> <workdir>/implied.md   the dry mass or Cd factor that reproduces each measured apogee, and the peak speed it predicts,
# 5. `flight_comparison rasaero`    -> <workdir>/rasaero.md    the RASAero II fixtures; the local supersonic motors need BOWSHOCK_RASP_ENG="$HOME/Documents/RASAero II/rasp.eng".
# 6. `flight_comparison rasaero-ork` -> <workdir>/rasaero-ork.md  RASAero II's own runs of the seven .ork flights (tools/flight-comparison/rasaero-on-ork.csv, from the VM run),
# 7. `flight_comparison gap`       -> <workdir>/gap.md        Cd by term of the three programs and the apogee each term carries (RASAero II's terms from
#    tools/flight-comparison/rasaero-aero.csv, its Aero Plots tables); `flight_comparison gap-data` -> <workdir>/gap-data.md, RASAero II and Bowshock against
#    measured fin increments and coast Cd. <workdir>/dump holds the coast Cd of Bowshock's flights for coast-logs/coast_from_state.py,
# 8. WRITE_DOCS=1: tools/flight-comparison/make_flight_comparison.py <workdir> rewrites docs/flight-comparison.md from the files above, the committed CSVs and coast-logs/.
# SKIP_OPENROCKET=1 reuses <workdir>/ref (it is also the LFL_REF of the coast-drag scripts in coast-logs/). All the files are concatenated into <workdir>/flight-comparison.md.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
WORK="${1:-${TMPDIR:-/tmp}/bowshock-flights}"
mkdir -p "$WORK/ref"
cd "$ROOT"
cargo build -q --release -p bowshock-sim --example flight_comparison
BIN="$ROOT/target/release/examples/flight_comparison"
if [ "${SKIP_OPENROCKET:-0}" != 1 ]; then
  for id in $("$BIN" ids); do
    ork="$(jq -r .ork "crates/bowshock/assets/validation/flights/ork/$id.json")"
    HARNESS_SITE="$("$BIN" harness-site "$id")" tools/openrocket-harness/run.sh "crates/bowshock/assets/validation/flights/ork/$ork" "$WORK/ref" >/dev/null
  done
fi
"$BIN" table "$WORK/ref" > "$WORK/table.md"
"$BIN" decompose "$WORK/ref" > "$WORK/decompose.md"
"$BIN" implied "$WORK/ref" > "$WORK/implied.md"
"$BIN" rasaero > "$WORK/rasaero.md"
"$BIN" rasaero-ork tools/flight-comparison/rasaero-on-ork.csv "$WORK/ref" > "$WORK/rasaero-ork.md"
mkdir -p "$WORK/dump"
GAP_DUMP="$WORK/dump" "$BIN" gap "$WORK/ref" tools/flight-comparison/rasaero-aero.csv tools/flight-comparison/rasaero-on-ork.csv > "$WORK/gap.md"
"$BIN" gap-data tools/flight-comparison/rasaero-aero.csv > "$WORK/gap-data.md"
cat "$WORK/table.md" "$WORK/implied.md" "$WORK/decompose.md" "$WORK/rasaero.md" > "$WORK/flight-comparison.md"
echo "wrote $WORK/flight-comparison.md"
if [ "${WRITE_DOCS:-0}" = 1 ]; then
  python3 tools/flight-comparison/make_flight_comparison.py "$WORK"
  echo "wrote docs/flight-comparison.md"
fi
