#!/bin/sh
# Bowshock's side of the supersonic comparison, and the reductions that use it. Usage: tools/supersonic-gap/run.sh [workdir]   (default /tmp/bowshock-supersonic)
# The pending fixtures other than qu8k fly from RASAero II's own motor file: BOWSHOCK_RASP_ENG="$HOME/Documents/RASAero II/rasp.eng".
# RASAero II's tables (rasaero-aero-supersonic.csv) are stored; to make them again: tools/compare-rasaero/vm/README.md, "Supersonic fixtures".
set -e
cd "$(dirname "$0")/../.."
W="${1:-/tmp/bowshock-supersonic}"
mkdir -p "$W"
cargo build --release -p bowshock-sim --example supersonic_gap
B="${CARGO_TARGET_DIR:-target}/release/examples/supersonic_gap"
for id in $("$B" ids); do
  "$B" grid "$id" > "$W/$id-grid.csv"
  "$B" grid "$id" --noprot > "$W/$id-grid-noprot.csv"
  "$B" sea "$id" > "$W/$id-sea.csv"
  "$B" sea "$id" --ras > "$W/$id-sea-ras.csv"
  "$B" sea "$id" --ras --noprot > "$W/$id-sea-ras-noprot.csv"
  "$B" sea "$id" --ras --noprot --nofins > "$W/$id-sea-ras-bare.csv"
  "$B" sea "$id" --ras --noprot --sharp > "$W/$id-sea-ras-sharp.csv"
  "$B" fly "$id" --traj "$W/$id-traj.csv"
done
"$B" fly qu8k --noprot --traj "$W/qu8k-noprot-traj.csv" > /dev/null
"$B" grid qu8k --guides 1.021,1.021 > "$W/qu8k-grid-guides.csv"   # the guide of RASAero II's file, which the rocket did not have
D=tools/supersonic-gap
{
  echo "# Supersonic gap: generated tables"; echo
  echo "## RASAero II against Bowshock, by term (sea level, RASAero II's surface setting, all turbulent)"
  python3 "$D/terms.py" summary "$W"
  python3 "$D/terms.py" table "$W"
  echo; echo "## The apogee RASAero II's terms carry"; echo
  python3 "$D/terms.py" walk "$W" "$B"
  echo; echo "# Qu8k"; echo
  python3 "$D/qu8k_reduce.py" "$W"
  echo; echo "# Proteus 6"; echo
  python3 "$D/proteus6_reduce.py" "$W"
} > "$W/supersonic-gap-tables.md"
echo "wrote $W/supersonic-gap-tables.md"
