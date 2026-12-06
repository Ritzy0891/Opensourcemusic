# Opensourcemusic

Reproductor de música local, minimalista y ligero, para GNOME. Escrito en Rust con GTK4/libadwaita y GStreamer.

> Estado: esqueleto inicial. Lee `~/Música` (tu carpeta de música XDG), muestra la lista de canciones y reproduce con play/pausa, anterior/siguiente y barra de posición.

## Requisitos

- Rust estable reciente (instálalo con [rustup](https://rustup.rs)).
- GTK ≥ 4.14, libadwaita ≥ 1.5, GStreamer ≥ 1.22.

### Fedora

```sh
sudo dnf install gcc pkgconf-pkg-config gtk4-devel libadwaita-devel \
  gstreamer1-devel gstreamer1-plugins-base-devel gstreamer1-plugins-bad-free-devel \
  gstreamer1-plugins-good
```

### Ubuntu / Debian

```sh
sudo apt install build-essential pkg-config libgtk-4-dev libadwaita-1-dev \
  libgstreamer1.0-dev libgstreamer-plugins-base1.0-dev libgstreamer-plugins-bad1.0-dev \
  gstreamer1.0-plugins-good
```

### Arch

```sh
sudo pacman -S --needed base-devel gtk4 libadwaita \
  gstreamer gst-plugins-base gst-plugins-good gst-plugins-bad-libs
```

## Compilar y ejecutar

```sh
cargo run --release
```

## Estructura

```
src/
  main.rs      arranque de GStreamer y la aplicación
  library.rs   escaneo de la carpeta de música y metadatos (lofty)
  player.rs    envoltorio de GstPlay, solo audio
  ui.rs        ventana: lista de canciones y barra de reproducción
```

## Próximos pasos

- Caché JSON de la biblioteca y carátulas embebidas.
- Pestañas Canciones / Álbumes / Artistas / Top y vista «Reproduciendo ahora».
- Letras `.lrc` sincronizadas (también por palabra) y modo karaoke.
- Cola, atajos de teclado, MPRIS y recordar el estado.
- Conteo local de reproducciones.

## Licencia

GPL-3.0-or-later. Ver [LICENSE](LICENSE).
