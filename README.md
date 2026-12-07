# Opensourcemusic

Reproductor de música local para GNOME, minimalista y muy ligero. Está escrito
en Rust con GTK4/libadwaita y GStreamer, y no necesita cuenta ni internet.

## Funciones

- **Biblioteca**: elige una carpeta y la app lee títulos, artistas y carátulas
  de tus archivos (FLAC, Opus, MP3, WAV, OGG, M4A/AAC, WMA, AIFF, APE…). Si la
  carpeta cambia, la lista se actualiza sola. Tiene pestañas Canciones y
  Artistas, y la búsqueda está siempre a mano en la barra superior.
- **Reproduciendo ahora**: carátula grande y controles a un lado, y letra
  sincronizada al otro, con la línea actual resaltada. Pulsa una línea para
  saltar a ese momento. La letra se lee de un `.lrc` (también con tiempos por
  palabra), de subtítulos `.srt`/`.vtt` o de la propia etiqueta del archivo.
- **Karaoke** a pantalla completa (Ctrl+K), con letra enorme y palabra por
  palabra si el `.lrc` lo trae.
- **Cola** con miniaturas, aleatorio y repetir (no / todas / una). En cada
  canción, el menú ⋮ (o el clic derecho) ofrece «Reproducir siguiente» y
  «Añadir a la cola».
- **Temas de color**: Blanco, Rosa, Orquídea, Lavanda, Azul y Menta, en claro
  u oscuro. Hay además dos temas «Color de la canción» que pintan el
  reproductor, o toda la app, con el color de la carátula que suena.
- **Integración con GNOME**: controles multimedia y teclas del teclado (MPRIS),
  atajos, volumen con ReplayGain, y al abrir la app vuelve a la canción y la
  posición donde la dejaste.
- **Poca memoria**: dibuja con la CPU y no carga los drivers de la GPU, por eso
  usa unos 80–100 MB con una biblioteca pequeña.

## Requisitos

- Rust estable reciente ([rustup](https://rustup.rs)).
- GTK ≥ 4.14, libadwaita ≥ 1.7 y GStreamer ≥ 1.22. Los tienen Fedora 42 o
  posterior, Ubuntu 25.10 o posterior y Arch.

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

## Instalar

```sh
git clone https://github.com/Ritzy0891/Opensourcemusic.git
cd Opensourcemusic
./install.sh             # compila e instala en ~/.local (sin sudo), con icono
./install.sh uninstall   # lo quita
```

Después búscalo como «Opensourcemusic» en Actividades. Para probarlo sin
instalar, ejecuta `cargo run --release`.

## Windows (experimental)

> ⚠️ La versión para Windows es **experimental**: compila y arranca en las
> pruebas automáticas, pero todavía no se ha probado en un PC real con Windows.
> Si la pruebas, cuéntanos qué tal en un *issue*.

Es la misma app, con GTK y GStreamer incluidos (no hay que instalar nada más).
En vez de MPRIS usa los controles multimedia de Windows (teclas multimedia y
el panel que aparece al cambiar el volumen).

1. Abre [las compilaciones de `main`](https://github.com/Ritzy0891/Opensourcemusic/actions/workflows/build.yml?query=branch%3Amain)
   y entra en la más reciente con ✅ (hace falta iniciar sesión en GitHub).
2. En **Artifacts**, descarga **Opensourcemusic-Windows-instalador** (o
   **-portable** si no quieres instalar) y descomprime el .zip.
3. Ejecuta el instalador. Si aparece «Windows protegió su PC» (el instalador
   no está firmado), pulsa **Más información → Ejecutar de todas formas**.
   Se instala solo para tu usuario, sin permisos de administrador.

Para compilarla tú mismo: instala [MSYS2](https://www.msys2.org), abre la
consola «MSYS2 UCRT64» y sigue los pasos de `.github/workflows/build.yml`
(`cargo build --release` y luego `windows/bundle.sh`).

## Búsqueda en internet (opcional, apagada por defecto)

En el menú ☰ puedes activar «Buscar letras y carátulas en internet». Solo se
usa con la canción que suena y solo si le falta la letra o la carátula: las
letras vienen de [LRCLIB](https://lrclib.net) y las carátulas de
[MusicBrainz](https://musicbrainz.org) / Cover Art Archive. Únicamente se
envían el artista, el título, el álbum y la duración, y lo encontrado se
guarda en `~/.cache/opensourcemusic` para no volver a pedirlo.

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
| Esc | Volver a la biblioteca / limpiar la búsqueda |
| Ctrl+K | Karaoke a pantalla completa (Esc para salir) |
| Ctrl+O | Elegir carpeta de música |
| Ctrl+Q | Salir |

## Dónde guarda sus datos

- `~/.config/opensourcemusic/`: carpeta de música, tema y opción de internet.
- `~/.local/state/opensourcemusic/state`: última canción, posición, volumen…
- `~/.local/share/opensourcemusic/plays`: conteo local de escuchas.
- `~/.cache/opensourcemusic/`: letras y carátulas descargadas (si activas internet).

En Windows, todo va en `%LOCALAPPDATA%\opensourcemusic\` (la caché, en la
caché de internet de Windows).

## Estructura del código

```
src/
  main.rs      arranque (GStreamer, dibujo por CPU, ajustes de memoria)
  ui.rs        ventana: biblioteca, barra inferior, «Reproduciendo ahora», cola
  theme.rs     temas de color y color de la canción
  library.rs   escaneo de la carpeta y metadatos (lofty)
  player.rs    reproducción con GstPlay, solo audio
  covers.rs    carátulas incrustadas o de la carpeta, recortadas en cuadrado
  lyrics.rs    letras LRC (con tiempos por palabra), SRT y VTT
  karaoke.rs   modo karaoke a pantalla completa
  queue.rs     cola, aleatorio, repetir, reproducir siguiente
  groups.rs    agrupación por álbum y artista
  playlists.rs listas .m3u/.m3u8
  stats.rs     conteo local de escuchas
  mpris.rs     controles de GNOME y teclas multimedia
  smtc.rs      lo mismo en Windows (solo se compila allí)
  state.rs     recuerda la sesión al cerrar
  online.rs    búsqueda opcional de letras y carátulas
data/          archivo .desktop e icono
windows/       empaquetado e instalador de Windows
```

## Contribuir

Los issues y pull requests son bienvenidos. Antes de enviar cambios, ejecuta
`cargo clippy --all-targets` y `cargo test`.

## Licencia

GPL-3.0-or-later. Ver [LICENSE](LICENSE).
