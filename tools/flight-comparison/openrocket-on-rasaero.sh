#!/usr/bin/env bash
# The RASAero II comparison flights (the fixtures with a RASAero II prediction) flown in OpenRocket: measured / Bowshock / OpenRocket / RASAero II.
#
#   tools/flight-comparison/openrocket-on-rasaero.sh [workdir]     # default workdir: ${TMPDIR:-/tmp}/bowshock-ork-on-rasaero
#
# 1. `ork_on_rasaero export`: each fixture as a Bowshock document, exported with the `.ork` exporter (<workdir>/<id>.ork), with the motor curve Bowshock flies as a
#    RASP file (<workdir>/motors/<id>.eng) and Bowshock's own numbers (<workdir>/meta.json). The pending (supersonic) fixtures need BOWSHOCK_RASP_ENG, RASAero II's own
#    rasp.eng (not redistributable); without it they are left out.
# 2. tools/openrocket-harness flies each file in the real OpenRocket (HARNESS_MOTORS adds the RASP files to its motor database, HARNESS_RESOLVE_MOTORS gives the file's
#    motors the digest OpenRocket finds a motor by): the stored simulation, no gusts, at the fixture's site, OpenRocket's own 50 ms step.
# 3. `ork_on_rasaero table`: the CSV, written to tools/flight-comparison/openrocket-on-rasaero.csv (and <workdir>/openrocket-on-rasaero.csv).
# Needs the OpenRocket jar (see tools/openrocket-harness/README.md) and java.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
WORK="${1:-${TMPDIR:-/tmp}/bowshock-ork-on-rasaero}"
rm -rf "$WORK"
mkdir -p "$WORK/out"
cd "$ROOT"
cargo build -q --release -p bowshock-sim --example ork_on_rasaero
BIN="$ROOT/target/release/examples/ork_on_rasaero"
"$BIN" export "$WORK"
for ork in "$WORK"/*.ork; do
  id="$(basename "$ork" .ork)"
  HARNESS_MOTORS="$WORK/motors" HARNESS_RESOLVE_MOTORS=1 HARNESS_VARIANTS=stored tools/openrocket-harness/run.sh "$ork" "$WORK/out" >/dev/null
  echo "flew $id"
done
"$BIN" table "$WORK" > "$WORK/openrocket-on-rasaero.csv" 2> "$WORK/summary.txt"
cat "$WORK/summary.txt"
cp "$WORK/openrocket-on-rasaero.csv" tools/flight-comparison/openrocket-on-rasaero.csv
echo "wrote tools/flight-comparison/openrocket-on-rasaero.csv"
