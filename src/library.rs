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
    /// Fecha de modificación del archivo (segundos Unix), para «Recientes».
    pub added: u64,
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

    let added = std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs());
    let mut track = Track {
        path: path.to_owned(),
        title: fallback_title,
        artist: "Artista desconocido".into(),
        album: "Álbum desconocido".into(),
        disc: 0,
        number: 0,
        duration_secs: 0,
        added,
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
    tidy(&mut track);
    track
}

/// Arregla títulos de vídeos descargados: «Artista - Canción (Official
/// Video)» → título «Canción» (y el artista, si no lo había).
fn tidy(track: &mut Track) {
    let cleaned = clean_title(&track.title);
    let unknown_artist = track.artist == "Artista desconocido";
    track.title = match cleaned.split_once(" - ") {
        Some((left, right))
            if unknown_artist
                || left
                    .trim()
                    .eq_ignore_ascii_case(primary_artist(&track.artist)) =>
        {
            if unknown_artist {
                track.artist = left.trim().to_owned();
            }
            right.trim().to_owned()
        }
        _ => cleaned,
    };
    if track.title.is_empty() {
        track.title = track
            .path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
    }
}

/// Primer artista de «A, B», «A feat. B» o «A ft. B».
pub fn primary_artist(artist: &str) -> &str {
    let lower = artist.to_lowercase();
    let cut = [", ", " feat. ", " feat ", " ft. ", " featuring "]
        .iter()
        .filter_map(|sep| lower.find(sep))
        .min()
        .unwrap_or(artist.len());
    // Los separadores son ASCII: el índice vale también en el original.
    artist[..cut].trim()
}

/// Quita el número de pista inicial y añadidos como «(Official Video)».
pub fn clean_title(title: &str) -> String {
    const NOISE: &[&str] = &[
        "official",
        "video",
        "audio",
        "lyric",
        "letra",
        "visualizer",
        "hd",
        "4k",
        "remaster",
    ];
    let mut out = String::new();
    let mut rest = title;
    while let Some(start) = rest.find(['(', '[']) {
        let close = if rest[start..].starts_with('(') {
            ')'
        } else {
            ']'
        };
        let Some(len) = rest[start..].find(close) else {
            break;
        };
        let inside = rest[start + 1..start + len].to_lowercase();
        out.push_str(&rest[..start]);
        if !NOISE.iter().any(|n| inside.contains(n)) {
            out.push_str(&rest[start..=start + len]);
        }
        rest = &rest[start + len + 1..];
    }
    out.push_str(rest);
    let out = out.trim();
    // «023 - Canción» → «Canción».
    let out = match out.split_once(" - ") {
        Some((n, t)) if n.trim().chars().all(|c| c.is_ascii_digit()) => t,
        _ => out,
    };
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Formatea segundos como m:ss.
pub fn format_time(secs: u64) -> String {
    format!("{}:{:02}", secs / 60, secs % 60)
}

/// Devuelve al sistema la memoria libre que glibc retiene (tras el escaneo
/// o tras decodificar carátulas).
pub fn release_free_memory() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        unsafe extern "C" {
            fn malloc_trim(pad: usize) -> i32;
        }
        // SAFETY: malloc_trim solo libera memoria no usada del allocator.
        unsafe { malloc_trim(0) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(title: &str, artist: &str) -> Track {
        Track {
            path: PathBuf::from("/m/001 - x.opus"),
            title: title.into(),
            artist: artist.into(),
            album: "Álbum desconocido".into(),
            disc: 0,
            number: 0,
            duration_secs: 0,
            added: 0,
        }
    }

    #[test]
    fn tidies_video_titles() {
        let mut t = track("Charli xcx - B2b (official lyric video)", "Charli xcx");
        tidy(&mut t);
        assert_eq!((t.title.as_str(), t.artist.as_str()), ("B2b", "Charli xcx"));
        let mut t = track("Daft Punk - One More Time", "Artista desconocido");
        tidy(&mut t);
        assert_eq!(
            (t.title.as_str(), t.artist.as_str()),
            ("One More Time", "Daft Punk")
        );
        // Un guion que no es «Artista - Título» se respeta.
        let mut t = track("Part 1 - Intro", "Aphex Twin");
        tidy(&mut t);
        assert_eq!(t.title, "Part 1 - Intro");
        let mut t = track("Sweet Talk (Sped Up)", "Samantha Jade");
        tidy(&mut t);
        assert_eq!(t.title, "Sweet Talk (Sped Up)");
    }

    #[test]
    fn primary_artist_splits_collaborations() {
        assert_eq!(primary_artist("TV Girl, George Clanton"), "TV Girl");
        assert_eq!(primary_artist("Pitbull feat. Ne-Yo"), "Pitbull");
        assert_eq!(primary_artist("Simon & Garfunkel"), "Simon & Garfunkel");
    }
}
