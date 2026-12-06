//! Escaneo de la carpeta de música y lectura de metadatos.

use std::path::{Path, PathBuf};

use gtk::glib;
use lofty::prelude::*;

/// Formatos que se listan. Que suenen depende de los códecs de GStreamer
/// instalados (m4a/aac, wma… pueden necesitar paquetes extra).
const EXTENSIONS: &[&str] = &[
    "flac", "opus", "mp3", "wav", "ogg", "oga", "m4a", "aac", "alac", "wma", "aiff", "aif", "ape",
    "wv", "mka", "spx",
];

pub fn is_audio_path(path: &Path) -> bool {
    is_audio(path)
}

/// La carpeta y todas sus subcarpetas (para vigilar cambios).
pub fn dirs(dir: &Path) -> Vec<PathBuf> {
    walkdir::WalkDir::new(dir)
        .follow_links(true)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_dir())
        .map(|e| e.into_path())
        .collect()
}

#[derive(Clone, Debug)]
pub struct Track {
    pub path: PathBuf,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub disc: u32,
    pub number: u32,
    pub duration_secs: u64,
}

/// Archivo de texto con la carpeta elegida por el usuario.
fn config_file() -> PathBuf {
    glib::user_config_dir()
        .join("opensourcemusic")
        .join("music-dir")
}

/// Carpeta elegida por el usuario o, si no hay ninguna, la carpeta de
/// música XDG (p. ej. ~/Música), o ~/Music.
pub fn music_dir() -> PathBuf {
    std::fs::read_to_string(config_file())
        .ok()
        .map(|s| PathBuf::from(s.trim_end_matches('\n')))
        .filter(|p| p.is_dir())
        .or_else(|| glib::user_special_dir(glib::UserDirectory::Music))
        .unwrap_or_else(|| glib::home_dir().join("Music"))
}

pub fn set_music_dir(dir: &Path) -> std::io::Result<()> {
    let file = config_file();
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(file, dir.as_os_str().as_encoded_bytes())
}

/// Recorre `dir` y devuelve las canciones ordenadas por artista, álbum y pista.
pub fn scan(dir: &Path) -> Vec<Track> {
    let mut tracks: Vec<Track> = walkdir::WalkDir::new(dir)
        .follow_links(true)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_file() && is_audio(e.path()))
        .map(|e| read_track(e.path()))
        .collect();

    release_free_memory();

    tracks.sort_by(|a, b| {
        let key = |t: &Track| {
            (
                t.artist.to_lowercase(),
                t.album.to_lowercase(),
                t.disc,
                t.number,
                t.path.clone(),
            )
        };
        key(a).cmp(&key(b))
    });
    tracks
}

fn is_audio(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
}

fn read_track(path: &Path) -> Track {
    let fallback_title = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();

    let mut track = Track {
        path: path.to_owned(),
        title: fallback_title,
        artist: "Artista desconocido".into(),
        album: "Álbum desconocido".into(),
        disc: 0,
        number: 0,
        duration_secs: 0,
    };

    // Sin carátulas por ahora: evita cargar imágenes en memoria al escanear.
    let options = lofty::config::ParseOptions::new().read_cover_art(false);
    let Ok(file) = lofty::probe::Probe::open(path).and_then(|p| p.options(options).read()) else {
        return track;
    };
    track.duration_secs = file.properties().duration().as_secs();

    if let Some(tag) = file.primary_tag().or_else(|| file.first_tag()) {
        if let Some(v) = tag.title().filter(|v| !v.trim().is_empty()) {
            track.title = v.into_owned();
        }
        if let Some(v) = tag.artist().filter(|v| !v.trim().is_empty()) {
            track.artist = v.into_owned();
        }
        if let Some(v) = tag.album().filter(|v| !v.trim().is_empty()) {
            track.album = v.into_owned();
        }
        track.disc = tag.disk().unwrap_or(0);
        track.number = tag.track().unwrap_or(0);
    }
    track
}

/// Formatea segundos como m:ss.
pub fn format_time(secs: u64) -> String {
    format!("{}:{:02}", secs / 60, secs % 60)
}

/// Devuelve al sistema la memoria libre que glibc retiene tras el escaneo.
fn release_free_memory() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        unsafe extern "C" {
            fn malloc_trim(pad: usize) -> i32;
        }
        // SAFETY: malloc_trim solo libera memoria no usada del allocator.
        unsafe { malloc_trim(0) };
    }
}
