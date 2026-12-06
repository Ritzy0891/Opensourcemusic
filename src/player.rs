//! Envoltorio fino sobre GstPlay (playbin3) solo para audio.

use std::path::Path;

use gst::ClockTime;
use gst::prelude::*;
use gtk::glib;

/// Eventos del reproductor que interesan a la interfaz (posiciones en segundos).
pub enum Event {
    Position(f64),
    Duration(u64),
    Playing(bool),
    EndOfStream,
    SeekDone,
    /// No se pudo reproducir (p. ej. falta un códec).
    Error,
}

pub struct Player {
    play: gst_play::Play,
}

impl Player {
    pub fn new() -> Self {
        let play = gst_play::Play::new(None::<gst_play::PlayVideoRenderer>);
        play.set_video_track_enabled(false);

        let mut config = play.config();
        config.set_position_update_interval(200);
        play.set_config(config).ok();

        // ReplayGain: iguala el volumen entre canciones si traen las
        // etiquetas; si no, no hace nada. Es un elemento ligero.
        match gst::ElementFactory::make("rgvolume").build() {
            Ok(rg) => play.pipeline().set_property("audio-filter", &rg),
            Err(_) => eprintln!("Sin ReplayGain (falta el elemento rgvolume)"),
        }

        Self { play }
    }

    /// Entrega los eventos en el hilo principal de GTK. Hay que guardar el
    /// guard devuelto mientras se quieran recibir eventos.
    pub fn watch(&self, mut f: impl FnMut(Event) + 'static) -> gst::bus::BusWatchGuard {
        use gst_play::PlayMessage as M;
        let secs = |t: Option<ClockTime>| t.map(|t| t.seconds()).unwrap_or(0);
        self.play
            .message_bus()
            .add_watch_local(move |_, msg| {
                match gst_play::PlayMessage::parse(msg) {
                    Ok(M::PositionUpdated(m)) => f(Event::Position(
                        m.position().map(|t| t.seconds_f64()).unwrap_or(0.0),
                    )),
                    Ok(M::DurationChanged(m)) => f(Event::Duration(secs(m.duration()))),
                    Ok(M::StateChanged(m)) => {
                        f(Event::Playing(m.state() == gst_play::PlayState::Playing))
                    }
                    Ok(M::EndOfStream(_)) => f(Event::EndOfStream),
                    Ok(M::SeekDone(_)) => f(Event::SeekDone),
                    Ok(M::Error(m)) => {
                        eprintln!("Error de reproducción: {}", m.error());
                        f(Event::Error)
                    }
                    _ => {}
                }
                glib::ControlFlow::Continue
            })
            .expect("El bus de GstPlay ya tiene un watch")
    }

    pub fn load_and_play(&self, path: &Path) {
        match glib::filename_to_uri(path, None) {
            Ok(uri) => {
                self.play.set_uri(Some(&uri));
                self.play.play();
            }
            Err(err) => eprintln!("Ruta no válida {}: {err}", path.display()),
        }
    }

    /// Carga en pausa en `secs` (para retomar donde se dejó).
    pub fn load_paused(&self, path: &Path, secs: f64) {
        if let Ok(uri) = glib::filename_to_uri(path, None) {
            self.play.set_uri(Some(&uri));
            self.play.pause();
            self.seek_secs(secs);
        }
    }

    pub fn play(&self) {
        self.play.play();
    }

    pub fn pause(&self) {
        self.play.pause();
    }

    /// `level` de 0 a 1 tal como lo mueve el usuario; se aplica en escala
    /// cúbica, que suena más natural que la lineal.
    pub fn set_volume(&self, level: f64) {
        self.play.set_volume(level.clamp(0.0, 1.0).powi(3));
    }

    pub fn stop(&self) {
        self.play.stop();
    }

    pub fn seek_secs(&self, secs: f64) {
        self.play.seek(ClockTime::from_seconds_f64(secs.max(0.0)));
    }
}
