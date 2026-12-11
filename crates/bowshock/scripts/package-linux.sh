#!/bin/sh
# Builds target/dist/Bowshock-<version>-linux-<arch>.tar.gz: the release binary, a desktop entry, the icon and an `install.sh` that puts them under
# ~/.local (or the prefix given as its argument) so Bowshock appears in the application menu and opens .bowshock / .bowasm files.
#   crates/bowshock/scripts/package-linux.sh            build, then package
#   BOWSHOCK_BIN=path/to/bowshock crates/bowshock/scripts/package-linux.sh   package an existing binary
set -eu
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../../.." && pwd)
version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$root/Cargo.toml" | head -n 1)
if [ -z "${BOWSHOCK_BIN:-}" ]; then
    (cd "$root" && cargo build --release -p bowshock)
    BOWSHOCK_BIN="$root/target/release/bowshock"
fi
name="Bowshock-$version-linux-$(uname -m)"
stage="$root/target/dist-stage/$name"
rm -rf "$root/target/dist-stage"
mkdir -p "$stage" "$root/target/dist"
cp "$BOWSHOCK_BIN" "$stage/bowshock"
cp "$here/../assets/icons/bowshock.png" "$stage/bowshock.png"
cp "$root/LICENSE-MIT" "$root/LICENSE-APACHE" "$stage/"

cat > "$stage/bowshock.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=Bowshock
Comment=Design, fly and analyse rockets
Exec=bowshock %f
Icon=bowshock
Terminal=false
Categories=Science;Engineering;
MimeType=application/x-bowshock;application/x-bowshock-assembly;
DESKTOP

cat > "$stage/bowshock-mime.xml" <<MIME
<?xml version="1.0" encoding="UTF-8"?>
<mime-info xmlns="http://www.freedesktop.org/standards/shared-mime-info">
  <mime-type type="application/x-bowshock"><comment>Bowshock rocket</comment><glob pattern="*.bowshock"/></mime-type>
  <mime-type type="application/x-bowshock-assembly"><comment>Bowshock assembly</comment><glob pattern="*.bowasm"/></mime-type>
</mime-info>
MIME

cat > "$stage/install.sh" <<'INSTALL'
#!/bin/sh
# Installs Bowshock under ~/.local (or the prefix given as the first argument): run it from this folder.
set -eu
prefix=${1:-$HOME/.local}
here=$(cd "$(dirname "$0")" && pwd)
install -Dm755 "$here/bowshock" "$prefix/bin/bowshock"
install -Dm644 "$here/bowshock.png" "$prefix/share/icons/hicolor/256x256/apps/bowshock.png"
install -Dm644 "$here/bowshock.desktop" "$prefix/share/applications/bowshock.desktop"
install -Dm644 "$here/bowshock-mime.xml" "$prefix/share/mime/packages/bowshock.xml"
command -v update-mime-database >/dev/null && update-mime-database "$prefix/share/mime" || true
command -v update-desktop-database >/dev/null && update-desktop-database "$prefix/share/applications" || true
echo "Installed to $prefix/bin/bowshock"
INSTALL
chmod +x "$stage/install.sh"

out="$root/target/dist/$name.tar.gz"
tar -C "$root/target/dist-stage" -czf "$out" "$name"
rm -rf "$root/target/dist-stage"
echo "$out"
