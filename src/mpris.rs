//! MPRIS: controles de GNOME (menú de la barra superior, pantalla de
//! bloqueo) y teclas multimedia.

use std::rc::Rc;

use gtk::glib;
use mpris_server::{LoopStatus, Metadata, PlaybackStatus, Time, TrackId};
pub use mpris_server::Player;

use crate::library::Track;
use crate::queue::Repeat;

/// Crea el servicio D-Bus. Si no hay bus de sesión, la app sigue sin MPRIS.
pub async fn start() -> Option<Rc<Player>> {
    let player = Player::builder("Opensourcemusic")
        .identity("Opensourcemusic")
        .can_play(true)
        .can_pause(true)
        .can_go_next(true)
        .can_go_previous(true)
        .can_seek(true)
        .can_control(true)
        .can_raise(true)
        .can_quit(true)
        .desktop_entry(crate::APP_ID)
        .supported_uri_schemes(["file"])
        .supported_mime_types([
            "audio/flac",
            "audio/x-flac",
            "audio/ogg",
            "audio/opus",
            "audio/mpeg",
            "audio/x-wav",
        ])
        .build()
        .await
        .map_err(|e| eprintln!("MPRIS no disponible: {e}"))
        .ok()?;
    let player = Rc::new(player);
    glib::spawn_future_local(player.run());
    Some(player)
}

/// Lanza una actualización asíncrona sin esperar su resultado.
fn spawn<F>(player: &Rc<Player>, f: impl FnOnce(Rc<Player>) -> F + 'static)
where
    F: std::future::Future<Output = mpris_server::zbus::Result<()>> + 'static,
{
    let player = player.clone();
    glib::spawn_future_local(async move {
        if let Err(e) = f(player).await {
            eprintln!("MPRIS: {e}");
        }
    });
}

/// `art`: imagen de la carátula ya guardada en disco, si la hay.
pub fn set_track(player: &Rc<Player>, track: &Track, serial: u64, art: Option<&std::path::Path>) {
    let mut metadata = Metadata::builder()
        .title(track.title.clone())
        .artist([track.artist.clone()])
        .album(track.album.clone())
        .length(Time::from_secs(track.duration_secs as i64));
    let id = format!("/io/github/ritzy0891/Opensourcemusic/Track/{serial}");
    if let Ok(id) = TrackId::try_from(id.as_str()) {
        metadata = metadata.trackid(id);
    }
    if let Ok(uri) = glib::filename_to_uri(&track.path, None) {
        metadata = metadata.url(uri.as_str());
    }
    if let Some(uri) = art.and_then(|a| glib::filename_to_uri(a, None).ok()) {
        metadata = metadata.art_url(uri.as_str());
    }
    let metadata = metadata.build();
    if art.is_none() {
        player.set_position(Time::ZERO);
    }
    spawn(player, |p| async move { p.set_metadata(metadata).await });
}

pub fn set_playing(player: &Rc<Player>, playing: bool) {
    let status = if playing {
        PlaybackStatus::Playing
    } else {
        PlaybackStatus::Paused
    };
    spawn(player, move |p| async move {
        p.set_playback_status(status).await
    });
}

pub fn set_stopped(player: &Rc<Player>) {
    spawn(player, |p| async move {
        p.set_playback_status(PlaybackStatus::Stopped).await
    });
}

pub fn set_position(player: &Player, secs: f64) {
    player.set_position(Time::from_micros((secs * 1e6) as i64));
}

pub fn seeked(player: &Rc<Player>, secs: f64) {
    set_position(player, secs);
    let time = Time::from_micros((secs * 1e6) as i64);
    spawn(player, move |p| async move { p.seeked(time).await });
}

pub fn set_shuffle(player: &Rc<Player>, on: bool) {
    spawn(player, move |p| async move { p.set_shuffle(on).await });
}

pub fn set_repeat(player: &Rc<Player>, mode: Repeat) {
    let status = match mode {
        Repeat::Off => LoopStatus::None,
        Repeat::All => LoopStatus::Playlist,
        Repeat::One => LoopStatus::Track,
    };
    spawn(
        player,
        move |p| async move { p.set_loop_status(status).await },
    );
}

pub fn set_volume(player: &Rc<Player>, level: f64) {
    spawn(player, move |p| async move { p.set_volume(level).await });
}

pub fn repeat_from(status: LoopStatus) -> Repeat {
    match status {
        LoopStatus::None => Repeat::Off,
        LoopStatus::Playlist => Repeat::All,
        LoopStatus::Track => Repeat::One,
    }
}
