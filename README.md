# Opensourcemusic

Reproductor de música local, minimalista y ligero, para GNOME. Escrito en Rust con GTK4/libadwaita y GStreamer.

> Estado: primeras iteraciones. Lista de canciones con carátulas, reproducción, vista «Reproduciendo ahora» con letra sincronizada (`.lrc`, o subtítulos `.srt`/`.vtt` al lado) (clic en una línea para saltar), modo karaoke a pantalla completa (por palabra si el .lrc lo trae), cola con aleatorio y repetir, búsqueda (empieza a escribir) y pestañas Canciones, Álbumes, Artistas, Listas (.m3u de tu carpeta) y Top (más escuchadas por semana, mes o siempre; el conteo es local). La carpeta de música se elige con el botón de la barra superior y se vuelve a leer sola cuando cambia. Volumen (con ReplayGain si las canciones lo traen).

## Requisitos

- Rust estable reciente (instálalo con [rustup](https://rustup.rs)).
- GTK ≥ 4.14, libadwaita ≥ 1.7 (Fedora 42+, Ubuntu 25.10+, Arch), GStreamer ≥ 1.22.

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

## Instalar (solo para tu usuario, sin sudo)

```sh
./install.sh             # compila e instala en ~/.local, con icono y entrada en Actividades
./install.sh uninstall   # lo quita
```

## Búsqueda en internet (opcional, apagada por defecto)

En el menú ☰ puedes activar «Buscar letras y carátulas en internet». Solo se usa
con la canción que suena y solo si falta la letra o la carátula: letras de
[LRCLIB](https://lrclib.net) y carátulas de [MusicBrainz](https://musicbrainz.org) /
Cover Art Archive. Se envía únicamente artista, título, álbum y duración, y lo
encontrado se guarda en `~/.cache/opensourcemusic` para no volver a pedirlo.

## Atajos de teclado

| Atajo | Acción |
|---|---|
| Espacio | Reproducir / pausar |
| Ctrl+→ / Ctrl+← | Siguiente / anterior |
| Mayús+→ / Mayús+← | Avanzar / retroceder 10 s |
| Ctrl+S | Aleatorio |
| Ctrl+R | Repetir (no / todas / una) |
| Ctrl+F (o empezar a escribir) | Buscar |
| Ctrl+L | Abrir o cerrar «Reproduciendo ahora» |
| Ctrl+K | Karaoke a pantalla completa (Esc para salir) |
| Ctrl+O | Elegir carpeta de música |
| Ctrl+Q | Salir |

Las teclas multimedia y los controles de GNOME funcionan mediante MPRIS.

## Estructura

```
src/
  main.rs      arranque de GStreamer y la aplicación
  library.rs   escaneo de la carpeta de música y metadatos (lofty)
  player.rs    envoltorio de GstPlay, solo audio
  covers.rs    carátulas incrustadas o de la carpeta, escaladas
  lyrics.rs    lectura de letras LRC (también tiempos por palabra)
  karaoke.rs   modo karaoke a pantalla completa
  online.rs    búsqueda opcional de letras y carátulas (LRCLIB, MusicBrainz)
  queue.rs     cola, aleatorio y repetir
  groups.rs    agrupación por álbum y artista
  playlists.rs lectura de listas .m3u/.m3u8
  stats.rs     conteo local de escuchas para la pestaña Top
  mpris.rs     controles de GNOME y teclas multimedia (MPRIS)
  state.rs     recuerda canción, posición, aleatorio y repetir
data/          archivo .desktop e icono
  ui.rs        ventana, barra inferior y hoja «Reproduciendo ahora»
```

## Próximos pasos

- Caché JSON de la biblioteca.

## Licencia

GPL-3.0-or-later. Ver [LICENSE](LICENSE).
