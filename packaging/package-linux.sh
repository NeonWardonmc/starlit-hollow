#!/usr/bin/env bash
# Builds dist/StarlitHollow-<version>-linux-x86_64.tar.gz: the game, an icon,
# a launcher entry and an install script. Needs the libraries listed in the
# README (ALSA, udev, X11/Wayland, OpenGL) to build.
set -euo pipefail
cd "$(dirname "$0")/.."

VERSION=$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)
NAME="StarlitHollow-$VERSION-linux-x86_64"

cargo build --release --target-dir target/installer

rm -rf "dist/$NAME"
mkdir -p "dist/$NAME"
cp target/installer/release/starlit-hollow "dist/$NAME/"
cp packaging/icon.png "dist/$NAME/starlit-hollow.png"
cp packaging/starlit-hollow.desktop README.md LICENSE "dist/$NAME/"
cat > "dist/$NAME/install.sh" <<'EOF'
#!/usr/bin/env bash
# Installs Starlit Hollow for the current user (no root needed).
set -e
here="$(cd "$(dirname "$0")" && pwd)"
mkdir -p ~/.local/bin ~/.local/share/applications ~/.local/share/icons/hicolor/256x256/apps
install -m 755 "$here/starlit-hollow" ~/.local/bin/starlit-hollow
install -m 644 "$here/starlit-hollow.png" ~/.local/share/icons/hicolor/256x256/apps/starlit-hollow.png
sed "s|^Exec=.*|Exec=$HOME/.local/bin/starlit-hollow|" "$here/starlit-hollow.desktop" > ~/.local/share/applications/starlit-hollow.desktop
echo "Installed. Find Starlit Hollow in your app menu, or run ~/.local/bin/starlit-hollow"
EOF
chmod +x "dist/$NAME/install.sh" "dist/$NAME/starlit-hollow"

tar -C dist -czf "dist/$NAME.tar.gz" "$NAME"
rm -rf "dist/$NAME"
echo "Made dist/$NAME.tar.gz"
