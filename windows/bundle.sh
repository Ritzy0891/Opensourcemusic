#!/usr/bin/env bash
# Empaqueta Opensourcemusic para Windows con GTK, libadwaita y GStreamer
# dentro, a partir de una compilación en MSYS2 (entorno UCRT64).
# Uso (desde la raíz del repo, en la consola «MSYS2 UCRT64»):
#   windows/bundle.sh            → dist/Opensourcemusic/
set -euo pipefail

ID=io.github.ritzy0891.Opensourcemusic
PREFIX=${MINGW_PREFIX:-/ucrt64}
OUT=dist/Opensourcemusic
EXE=target/release/opensourcemusic.exe

rm -rf "$OUT"
mkdir -p "$OUT/bin" "$OUT/lib/gstreamer-1.0" "$OUT/libexec/gstreamer-1.0" \
    "$OUT/share/glib-2.0/schemas" "$OUT/share/icons"

cp "$EXE" "$OUT/bin/"

# Solo los plugins de GStreamer que hacen falta para reproducir
# flac/opus/ogg/mp3/wav por la tarjeta de sonido: menos disco y menos RAM.
PLUGINS="coreelements playback typefindfunctions audioconvert audioresample
volume autodetect wasapi wasapi2 directsound flac opus ogg vorbis wavparse
mpg123 audioparsers id3demux apetag app"
for p in $PLUGINS; do
    f="$PREFIX/lib/gstreamer-1.0/libgst$p.dll"
    if [ -f "$f" ]; then cp "$f" "$OUT/lib/gstreamer-1.0/"; else echo "Aviso: falta el plugin $p"; fi
done
cp "$PREFIX/libexec/gstreamer-1.0/gst-plugin-scanner.exe" "$OUT/libexec/gstreamer-1.0/" || true

# Cargadores de imágenes (carátulas jpg/png) de gdk-pixbuf.
PIXBUF=lib/gdk-pixbuf-2.0/2.10.0
mkdir -p "$OUT/$PIXBUF/loaders"
for l in png jpeg svg; do
    cp "$PREFIX/$PIXBUF/loaders/"*"pixbufloader"*"$l"*.dll "$OUT/$PIXBUF/loaders/" 2>/dev/null || true
done

# Todas las DLL de las que dependen el programa, los plugins y los cargadores.
mapfile -t BINS < <(find "$OUT" -name '*.exe' -o -name '*.dll')
ldd "${BINS[@]}" | awk '{print $3}' | grep -i "^$PREFIX/bin/" | sort -u |
    while read -r dll; do cp -n "$dll" "$OUT/bin/"; done

# Caché de cargadores con rutas relativas a la carpeta de la app
# (gdk-pixbuf las resuelve respecto a la carpeta que contiene bin\).
if ls "$OUT/$PIXBUF/loaders/"*.dll >/dev/null 2>&1; then
    ROOT=$(cygpath -m "$(realpath "$OUT")")
    "$PREFIX/bin/gdk-pixbuf-query-loaders.exe" "$ROOT/$PIXBUF/loaders/"*.dll |
        sed "s|$ROOT/||g" > "$OUT/$PIXBUF/loaders.cache"
    cat "$OUT/$PIXBUF/loaders.cache" | grep '^"lib' || true
fi

# Esquemas de GSettings (los usa GTK) e iconos.
cp "$PREFIX/share/glib-2.0/schemas/"org.gtk.* "$OUT/share/glib-2.0/schemas/" 2>/dev/null || true
glib-compile-schemas "$OUT/share/glib-2.0/schemas"
cp -r "$PREFIX/share/icons/hicolor" "$OUT/share/icons/" 2>/dev/null || mkdir -p "$OUT/share/icons/hicolor"
if [ -d "$PREFIX/share/icons/Adwaita" ]; then
    mkdir -p "$OUT/share/icons/Adwaita"
    cp "$PREFIX/share/icons/Adwaita/index.theme" "$OUT/share/icons/Adwaita/"
    cp -r "$PREFIX/share/icons/Adwaita/symbolic" "$OUT/share/icons/Adwaita/" 2>/dev/null || true
    cp -r "$PREFIX/share/icons/Adwaita/scalable" "$OUT/share/icons/Adwaita/" 2>/dev/null || true
fi
install -Dm644 "data/$ID.svg" "$OUT/share/icons/hicolor/scalable/apps/$ID.svg"
for s in 32 48 128 256; do
    mkdir -p "$OUT/share/icons/hicolor/${s}x${s}/apps"
    rsvg-convert -w $s -h $s "data/$ID.svg" -o "$OUT/share/icons/hicolor/${s}x${s}/apps/$ID.png"
done
gtk4-update-icon-cache -qtf "$OUT/share/icons/hicolor" || true
gtk4-update-icon-cache -qtf "$OUT/share/icons/Adwaita" || true

cp LICENSE "$OUT/LICENSE.txt"
echo "Listo: $OUT ($(du -sh "$OUT" | cut -f1))"
