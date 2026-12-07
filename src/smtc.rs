//! Windows: controles multimedia del sistema (SMTC). Es la ventanita que
//! sale al pulsar las teclas multimedia o el volumen, y los controles de la
//! pantalla de bloqueo. Ofrece las mismas funciones que `mpris.rs`, así la
//! interfaz no necesita saber en qué sistema está.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gtk::glib;
use gtk::prelude::*;
use souvlaki::{
    MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig,
    SeekDirection,
};

use crate::library::Track;
use crate::queue::Repeat;

/// Órdenes que llegan desde Windows.
pub enum Command {
    Play,
    Pause,
    Toggle,
    Stop,
    Next,
    Previous,
    /// Avanzar (+) o retroceder (−) tantos segundos.
    SeekBy(f64),
    SetPosition(f64),
}

pub struct Player {
    controls: RefCell<MediaControls>,
    playing: Cell<bool>,
    stopped: Cell<bool>,
    position: Cell<f64>,
}

/// Engancha los controles a la ventana (hace falta su HWND, que existe
/// cuando la ventana ya se ha mostrado). Llama a `on_command` en el hilo
/// principal con cada orden.
pub fn start(window: &gtk::Window, on_command: impl Fn(Command) + 'static) -> Option<Rc<Player>> {
    let surface = window.surface()?;
    let surface = surface.downcast_ref::<gdk_win32::Win32Surface>()?;
    let hwnd = surface.handle().0;
    let config = PlatformConfig {
        display_name: "Opensourcemusic",
        dbus_name: "opensourcemusic",
        hwnd: Some(hwnd),
    };
    let mut controls = MediaControls::new(config)
        .map_err(|e| eprintln!("Controles multimedia no disponibles: {e:?}"))
        .ok()?;

    // Windows avisa desde otro hilo; las órdenes pasan al hilo principal.
    let (tx, rx) = async_channel::unbounded();
    controls
        .attach(move |event| {
            let command = match event {
                MediaControlEvent::Play => Command::Play,
                MediaControlEvent::Pause => Command::Pause,
                MediaControlEvent::Toggle => Command::Toggle,
                MediaControlEvent::Stop => Command::Stop,
                MediaControlEvent::Next => Command::Next,
                MediaControlEvent::Previous => Command::Previous,
                MediaControlEvent::Seek(SeekDirection::Forward) => Command::SeekBy(10.0),
                MediaControlEvent::Seek(SeekDirection::Backward) => Command::SeekBy(-10.0),
                MediaControlEvent::SeekBy(dir, d) => Command::SeekBy(match dir {
                    SeekDirection::Forward => d.as_secs_f64(),
                    SeekDirection::Backward => -d.as_secs_f64(),
                }),
                MediaControlEvent::SetPosition(MediaPosition(d)) => {
                    Command::SetPosition(d.as_secs_f64())
                }
                _ => return,
            };
            let _ = tx.send_blocking(command);
        })
        .map_err(|e| eprintln!("Controles multimedia no disponibles: {e:?}"))
        .ok()?;
    glib::spawn_future_local(async move {
        while let Ok(command) = rx.recv().await {
            on_command(command);
        }
    });

    Some(Rc::new(Player {
        controls: RefCell::new(controls),
        playing: Cell::new(false),
        stopped: Cell::new(true),
        position: Cell::new(0.0),
    }))
}

impl Player {
    fn publish(&self) {
        let progress = Some(MediaPosition(Duration::from_secs_f64(
            self.position.get().max(0.0),
        )));
        let playback = if self.stopped.get() {
            MediaPlayback::Stopped
        } else if self.playing.get() {
            MediaPlayback::Playing { progress }
        } else {
            MediaPlayback::Paused { progress }
        };
        if let Err(e) = self.controls.borrow_mut().set_playback(playback) {
            eprintln!("Controles multimedia: {e:?}");
        }
    }
}

/// `art`: imagen de la carátula ya guardada en disco, si la hay.
pub fn set_track(player: &Rc<Player>, track: &Track, _serial: u64, art: Option<&std::path::Path>) {
    // souvlaki lee la carátula de «file://» seguido de la ruta tal cual.
    let cover = art.map(|a| format!("file://{}", a.display()));
    let metadata = MediaMetadata {
        title: Some(&track.title),
        artist: Some(&track.artist),
        album: Some(&track.album),
        cover_url: cover.as_deref(),
        duration: Some(Duration::from_secs(track.duration_secs)),
    };
    if let Err(e) = player.controls.borrow_mut().set_metadata(metadata) {
        eprintln!("Controles multimedia: {e:?}");
    }
    if art.is_none() {
        player.position.set(0.0);
        player.stopped.set(false);
        player.publish();
    }
}

pub fn set_playing(player: &Rc<Player>, playing: bool) {
    player.playing.set(playing);
    player.stopped.set(false);
    player.publish();
}

pub fn set_stopped(player: &Rc<Player>) {
    player.playing.set(false);
    player.stopped.set(true);
    player.position.set(0.0);
    player.publish();
}

/// Se llama a menudo mientras suena: solo se guarda y se envía a Windows
/// en el siguiente cambio de estado o salto, para no gastar CPU.
pub fn set_position(player: &Player, secs: f64) {
    player.position.set(secs);
}

pub fn seeked(player: &Rc<Player>, secs: f64) {
    player.position.set(secs);
    player.publish();
}

// Los controles de Windows no muestran aleatorio, repetir ni volumen.
pub fn set_shuffle(_: &Rc<Player>, _: bool) {}
pub fn set_repeat(_: &Rc<Player>, _: Repeat) {}
pub fn set_volume(_: &Rc<Player>, _: f64) {}
