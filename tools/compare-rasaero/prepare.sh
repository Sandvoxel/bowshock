#!/usr/bin/env bash
# Step 1 of tools/compare-rasaero/run.sh: the rockets of the OpenRocket comparison (same .ork files, same sources) copied into
# <workdir>/rockets/, and OpenRocket's own numbers for them (tools/openrocket-harness) in <workdir>/ref/ (skipped for a rocket that has them).
#
#   tools/compare-rasaero/prepare.sh <workdir>
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
WORK="${1:?usage: prepare.sh <workdir>}"
JAR="${OPENROCKET_JAR:-/Applications/OpenRocket.app/Contents/Resources/app/OpenRocket.jar}"
FINAL="${SPACEPORT_FINAL:-$HOME/Desktop/Spaceport Design (FINAL NEEDS REVIEW).ork}"
SUBSCALE="${SPACEPORT_SUBSCALE:-$HOME/Downloads/old/SpaceportSubscale Rev 4.ork}"
mkdir -p "$WORK/rockets" "$WORK/ref"

unzip -o -q "$JAR" 'datafiles/examples/*' -d "$WORK/jar"
EX="$WORK/jar/datafiles/examples"
cp "$EX/A simple model rocket.ork" "$WORK/rockets/simple_model_rocket.ork"
cp "$EX/Dual parachute deployment.ork" "$WORK/rockets/dual_parachute.ork"
cp "$EX/Two-stage rocket.ork" "$WORK/rockets/two_stage.ork"
cp "$EX/Pods--airframes and winglets.ork" "$WORK/rockets/pods_winglets.ork"
cp "$EX/Pods--powered with recovery deployment.ork" "$WORK/rockets/pods_powered.ork"
cp "$EX/Tube fin rocket.ork" "$WORK/rockets/tube_fin_rocket.ork"
unzip -p "$EX/A simple model rocket.ork" rocket.ork | sed 's|<shape>ogive</shape>|<shape>conical</shape>|' > "$WORK/rockets/simple_conical_nose.ork"
[ -f "$FINAL" ] && cp "$FINAL" "$WORK/rockets/spaceport_final.ork"
[ -f "$SUBSCALE" ] && cp "$SUBSCALE" "$WORK/rockets/spaceport_subscale_rev4.ork"

for f in "$WORK"/rockets/*.ork; do
  stem="$(basename "$f" .ork)"
  [ -f "$WORK/ref/$stem.json" ] && continue
  "$ROOT/tools/openrocket-harness/run.sh" "$f" "$WORK/ref" >/dev/null
done
ls "$WORK/rockets" "$WORK/ref" | head -60
