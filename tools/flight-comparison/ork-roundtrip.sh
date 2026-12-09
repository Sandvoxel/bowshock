#!/usr/bin/env bash
# Does OpenRocket see the same rocket after Bowshock's .ork exporter? For each bundled OpenRocket design (the `ork` flight fixtures): import into Bowshock, export as
# .ork (`bowshock export-ork`), load that file in the real OpenRocket (tools/openrocket-harness) and compare its launch mass, CG, CP and stored-simulation apogee with
# what OpenRocket computes for the original file (the harness output of tools/flight-comparison/run.sh).
#
#   tools/flight-comparison/ork-roundtrip.sh [workdir] [ref-dir]
#     workdir  default ${TMPDIR:-/tmp}/bowshock-ork-roundtrip: the exported .ork files and the harness output
#     ref-dir  default ${TMPDIR:-/tmp}/bowshock-flights/ref: harness JSON of the originals (run.sh makes it; /tmp/orf/ref is the same)
# Prints one line per design and exits 1 when a mass, CG or CP differs by more than 1 %.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
WORK="${1:-${TMPDIR:-/tmp}/bowshock-ork-roundtrip}"
REF="${2:-${TMPDIR:-/tmp}/bowshock-flights/ref}"
mkdir -p "$WORK/out"
cd "$ROOT"
cargo build -q -p bowshock
BIN="$ROOT/target/debug/bowshock"
for ork in crates/bowshock/assets/validation/flights/ork/*.ork; do
  stem="$(basename "$ork" .ork)"
  "$BIN" export-ork "$ork" "$WORK/$stem.ork" 2>"$WORK/$stem.warnings" || { echo "$stem: export failed"; exit 1; }
  HARNESS_RESOLVE_MOTORS=1 HARNESS_VARIANTS=stored tools/openrocket-harness/run.sh "$WORK/$stem.ork" "$WORK/out" >/dev/null
done
python3 - "$WORK/out" "$REF" <<'PY'
import json, sys, glob, os
out, ref = sys.argv[1:3]
bad = 0
def cp(cfg):
    rows = [r for r in cfg["aero"] if abs(r["mach"] - 0.3) < 1e-6 and abs(r["alpha_deg"] - 2.0) < 1e-6]
    return rows[0]["cp_x"] if rows else None
def pct(a, b):
    return 100.0 * (a / b - 1.0) if a is not None and b else float("nan")
print(f"{'design':44} {'config':>8} {'mass %':>8} {'CG %':>8} {'CP %':>8}")
apogees = []
for path in sorted(glob.glob(os.path.join(out, "*.json"))):
    stem = os.path.basename(path)[:-5]
    new, old = json.load(open(path)), json.load(open(os.path.join(ref, stem + ".json")))
    if new["load_warnings"]:
        print(f"{stem}: OpenRocket warned: {new['load_warnings']}")
        bad += 1
    for i, (cn, co) in enumerate(zip(new["configs"], old["configs"])):
        m, g, c = pct(cn["launch_mass_kg"], co["launch_mass_kg"]), pct(cn["launch_cg_x"], co["launch_cg_x"]), pct(cp(cn), cp(co))
        flag = "" if all(abs(x) <= 1.0 for x in (m, g, c) if x == x) else "  <-- over 1 %"
        bad += bool(flag)
        print(f"{stem:44} {i:>8} {m:+8.3f} {g:+8.3f} {c:+8.3f}{flag}")
    # the stored simulations, in file order (configuration ids differ: the exporter names them its own way)
    so = [s for s in old["simulations"] if s["variant"] == "stored"]
    sn = [s for s in new["simulations"] if s["variant"] == "stored"]
    for a, b in zip(so, sn):
        apogees.append((stem, a["name"], a["results"].get("apogee_m"), b["results"].get("apogee_m")))
print()
print(f"{'design':44} {'stored simulation':36} {'orig m':>8} {'export m':>9} {'diff %':>7}")
for stem, name, a, b in apogees:
    print(f"{stem:44} {name[:36]:36} {a or float('nan'):8.1f} {b or float('nan'):9.1f} {pct(b, a):+7.2f}")
sys.exit(1 if bad else 0)
PY
