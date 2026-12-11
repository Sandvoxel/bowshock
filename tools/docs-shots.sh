#!/bin/bash
# Regenerates the guide's screenshots: runs every crates/bowshock/scripts/docs/*.drive headless with the wgpu renderer (which draws
# the 3D viewport, unlike tiny-skia) and copies the PNGs into guide/src/images/, scaled to 1600 px wide.
#   tools/docs-shots.sh            all scripts
#   tools/docs-shots.sh build      only build.drive
# A script's `# env: VAR=value ...` line sets its environment (an example: BOWSHOCK_EXAMPLE=<id>). Settings, the assemblies library and
# crash recovery go to a scratch folder, so the run never reads or writes yours and every run starts from the defaults.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
cargo build -q --release -p bowshock
scratch=$(mktemp -d)
out="$root/guide/src/images"
mkdir -p "$out"
scripts=("$@")
[ ${#scripts[@]} -eq 0 ] && scripts=($(ls crates/bowshock/scripts/docs/*.drive | xargs -n1 basename | sed 's/\.drive$//'))
for name in "${scripts[@]}"; do
    script="crates/bowshock/scripts/docs/$name.drive"
    env_vars=$(sed -n 's/^# env: *//p' "$script" | head -1)
    rm -rf "$scratch/$name" && mkdir -p "$scratch/$name/shots"
    env $env_vars BOWSHOCK_SETTINGS_FILE="$scratch/$name/settings.json" BOWSHOCK_ASSEMBLIES_DIR="$scratch/$name/asm" \
        BOWSHOCK_RECOVERY_DIR="$scratch/$name/rec" BOWSHOCK_HISTORY_DIR="$scratch/$name/hist" BOWSHOCK_RECENT_FILE="$scratch/$name/recent.txt" BOWSHOCK_SITES_FILE="$scratch/$name/sites.toml" ICED_TEST_BACKEND=wgpu \
        target/release/bowshock drive --example "$script" "$scratch/$name/shots" >/dev/null
    for png in "$scratch/$name/shots"/*.png; do
        sips --resampleWidth 1600 "$png" --out "$out/$(basename "$png")" >/dev/null
        echo "guide/src/images/$(basename "$png")"
    done
done
rm -rf "$scratch"
