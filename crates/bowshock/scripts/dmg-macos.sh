#!/bin/sh
# Builds target/dist/Bowshock-<version>-macos-<arch>.dmg: the app of `bundle-macos.sh` next to a link to /Applications, so the user drags it across.
#   crates/bowshock/scripts/dmg-macos.sh                       build for this Mac's architecture, bundle, make the image
#   BOWSHOCK_UNIVERSAL=1 crates/bowshock/scripts/dmg-macos.sh  build arm64 and x86_64 and join them with `lipo` (the release build)
# The app is ad-hoc signed only: on another Mac it opens with right-click > Open until the release is signed and notarised.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../../.." && pwd)
version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$root/Cargo.toml" | head -n 1)
cd "$root"
if [ "${BOWSHOCK_UNIVERSAL:-0}" = 1 ]; then
    for t in aarch64-apple-darwin x86_64-apple-darwin; do
        cargo build --release -p bowshock --target "$t"
    done
    mkdir -p target/universal
    lipo -create -output target/universal/bowshock target/aarch64-apple-darwin/release/bowshock target/x86_64-apple-darwin/release/bowshock
    BOWSHOCK_BIN="$root/target/universal/bowshock"
    arch=universal
else
    cargo build --release -p bowshock
    BOWSHOCK_BIN="$root/target/release/bowshock"
    arch=$(uname -m)
fi
export BOWSHOCK_BIN
app=$("$here/bundle-macos.sh")
stage="$root/target/dmg-stage"
rm -rf "$stage"
mkdir -p "$stage" "$root/target/dist"
cp -R "$app" "$stage/"
ln -s /Applications "$stage/Applications"
dmg="$root/target/dist/Bowshock-$version-macos-$arch.dmg"
rm -f "$dmg"
hdiutil create -volname "Bowshock $version" -srcfolder "$stage" -fs HFS+ -format UDZO -ov "$dmg" >/dev/null
rm -rf "$stage"
echo "$dmg"
