#!/bin/sh
# Compila e instala Opensourcemusic para tu usuario (~/.local), sin sudo.
# Uso: ./install.sh            instala
#      ./install.sh uninstall  desinstala
set -e
ID=io.github.ritzy0891.Opensourcemusic
PREFIX="${PREFIX:-$HOME/.local}"
BIN="$PREFIX/bin/opensourcemusic"
APPS="$PREFIX/share/applications"
ICONS="$PREFIX/share/icons/hicolor"

if [ "$1" = "uninstall" ]; then
    rm -f "$BIN" "$APPS/$ID.desktop" "$ICONS/scalable/apps/$ID.svg"
    echo "Desinstalado."
    exit 0
fi

cd "$(dirname "$0")"
cargo build --release
install -Dm755 target/release/opensourcemusic "$BIN"
install -d "$APPS"
sed "s|^Exec=.*|Exec=$BIN|" "data/$ID.desktop" > "$APPS/$ID.desktop"
install -Dm644 "data/$ID.svg" "$ICONS/scalable/apps/$ID.svg"
gtk-update-icon-cache -qtf "$ICONS" 2>/dev/null || true
update-desktop-database -q "$APPS" 2>/dev/null || true
echo "Instalado en $PREFIX. Búscalo como «Opensourcemusic» en Actividades."
