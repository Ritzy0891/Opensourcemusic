//! Búsqueda opcional en internet, apagada por defecto. Si se activa, para la
//! canción que suena busca la letra en LRCLIB y la carátula en MusicBrainz /
//! Cover Art Archive cuando no hay locales. Los resultados (también los
//! «no encontrado») se guardan en ~/.cache/opensourcemusic para no repetir.
//! No se envía nada salvo artista, título, álbum y duración.

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use gtk::glib;
use serde_json::Value;

use crate::library::Track;

const USER_AGENT: &str = "Opensourcemusic/0.1";

fn config_file() -> PathBuf {
    glib::user_config_dir()
        .join("opensourcemusic")
        .join("online")
}

pub fn enabled() -> bool {
    std::fs::read_to_string(config_file()).is_ok_and(|s| s.trim() == "1")
}

pub fn set_enabled(on: bool) {
    let file = config_file();
    let result = file
        .parent()
        .map(std::fs::create_dir_all)
        .unwrap_or(Ok(()))
        .and_then(|_| std::fs::write(&file, if on { "1" } else { "0" }));
    if let Err(e) = result {
        eprintln!("No se pudo guardar la opción: {e}");
    }
}

/// `Ok(None)`: el servicio dice que no existe (se recuerda en la caché).
/// `Err`: red caída o servicio ocupado (se volverá a intentar otro día).
type Fetch<T> = Result<Option<T>, ()>;

/// Letra (LRC si hay sincronizada, si no texto plano) de la canción.
pub fn lyrics(track: &Track) -> Option<String> {
    let (artist, title) = search_terms(track);
    let cache = cache_file("lyrics", &[&artist, &title], "lrc");
    if let Ok(text) = std::fs::read_to_string(&cache) {
        return (!text.is_empty()).then_some(text);
    }
    let found = fetch_lyrics(&artist, &title, track.duration_secs).ok()?;
    store(&cache, found.as_deref().unwrap_or("").as_bytes());
    found
}

fn fetch_lyrics(artist: &str, title: &str, duration: u64) -> Fetch<String> {
    let pick = |v: &Value| {
        ["syncedLyrics", "plainLyrics"]
            .iter()
            .find_map(|k| v[k].as_str().filter(|s| !s.trim().is_empty()))
            .map(str::to_owned)
    };
    if !artist.is_empty() {
        let duration = duration.to_string();
        let exact = fetch_json(
            "https://lrclib.net/api/get",
            &[
                ("artist_name", artist),
                ("track_name", title),
                ("duration", &duration),
            ],
        )?;
        if let Some(text) = exact.as_ref().and_then(pick) {
            return Ok(Some(text));
        }
    }
    let mut query = vec![("track_name", title)];
    if !artist.is_empty() {
        query.push(("artist_name", artist));
    }
    let Some(results) = fetch_json("https://lrclib.net/api/search", &query)? else {
        return Ok(None);
    };
    let results = results.as_array().map(Vec::as_slice).unwrap_or_default();
    // Preferimos una con letra sincronizada.
    Ok(results
        .iter()
        .find(|r| r["syncedLyrics"].as_str().is_some_and(|s| !s.is_empty()))
        .or(results.first())
        .and_then(pick))
}

/// Carátula (JPEG, 250 px) del álbum de la canción.
pub fn cover(track: &Track) -> Option<Vec<u8>> {
    let (artist, title) = search_terms(track);
    let album = known(&track.album, "Álbum desconocido");
    let cache = cache_file("covers", &[&artist, album.unwrap_or(&title)], "jpg");
    if let Ok(data) = std::fs::read(&cache) {
        return (!data.is_empty()).then_some(data);
    }
    let found = fetch_cover(&artist, &title, album).ok()?;
    store(&cache, found.as_deref().unwrap_or(&[]));
    found
}

fn fetch_cover(artist: &str, title: &str, album: Option<&str>) -> Fetch<Vec<u8>> {
    let Some(id) = release_id(artist, title, album)? else {
        return Ok(None);
    };
    fetch(
        &format!("https://coverartarchive.org/release/{id}/front-250"),
        &[],
    )
}

/// Busca en MusicBrainz el disco del álbum o, si no se conoce, de la canción.
fn release_id(artist: &str, title: &str, album: Option<&str>) -> Fetch<String> {
    let artist_q = if artist.is_empty() {
        String::new()
    } else {
        format!(" AND artist:\"{}\"", quote(artist))
    };
    let (endpoint, query) = match album {
        Some(album) => ("release", format!("release:\"{}\"{artist_q}", quote(album))),
        None => (
            "recording",
            format!("recording:\"{}\"{artist_q}", quote(title)),
        ),
    };
    let Some(json) = fetch_json(
        &format!("https://musicbrainz.org/ws/2/{endpoint}"),
        &[("query", &query), ("fmt", "json"), ("limit", "1")],
    )?
    else {
        return Ok(None);
    };
    let release = match album {
        Some(_) => &json["releases"][0],
        None => &json["recordings"][0]["releases"][0],
    };
    Ok(release["id"].as_str().map(str::to_owned))
}

fn quote(s: &str) -> String {
    s.replace('"', "")
}

fn fetch_json(url: &str, query: &[(&str, &str)]) -> Fetch<Value> {
    Ok(fetch(url, query)?.and_then(|body| serde_json::from_slice(&body).ok()))
}

/// GET con reintentos si el servicio está ocupado (503/429). A MusicBrainz
/// se le hace como mucho una petición por segundo, como pide.
fn fetch(url: &str, query: &[(&str, &str)]) -> Fetch<Vec<u8>> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .user_agent(USER_AGENT)
        .timeout_global(Some(Duration::from_secs(10)))
        .build()
        .into();
    for attempt in 0..3u32 {
        if url.contains("musicbrainz.org") {
            wait_for_musicbrainz();
        }
        let mut request = agent.get(url);
        for (k, v) in query {
            request = request.query(*k, *v);
        }
        match request.call() {
            Ok(mut response) => return response.body_mut().read_to_vec().map(Some).map_err(|_| ()),
            Err(ureq::Error::StatusCode(404)) => return Ok(None),
            // Ocupado: esperamos 2 s y luego 4 s antes de rendirnos por hoy.
            Err(ureq::Error::StatusCode(429 | 503)) => {
                std::thread::sleep(Duration::from_secs(2 << attempt))
            }
            Err(_) => return Err(()),
        }
    }
    Err(())
}

fn wait_for_musicbrainz() {
    static LAST: Mutex<Option<Instant>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(t) = *last {
        let gap = Duration::from_millis(1100);
        if let Some(wait) = gap.checked_sub(t.elapsed()) {
            std::thread::sleep(wait);
        }
    }
    *last = Some(Instant::now());
}

fn store(path: &PathBuf, data: &[u8]) {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(path, data);
}

fn cache_file(kind: &str, parts: &[&str], ext: &str) -> PathBuf {
    // FNV-1a: estable entre versiones, sin dependencias.
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in parts.join("\u{1f}").to_lowercase().bytes() {
        hash ^= byte as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    glib::user_cache_dir()
        .join("opensourcemusic")
        .join(kind)
        .join(format!("{hash:016x}.{ext}"))
}

fn known<'a>(value: &'a str, unknown: &str) -> Option<&'a str> {
    (!value.trim().is_empty() && value != unknown).then_some(value)
}

/// Artista y título limpios para buscar. Si el artista es desconocido y el
/// título es tipo «Artista - Canción (Official Video)», los separa.
fn search_terms(track: &Track) -> (String, String) {
    let mut title = clean_title(&track.title);
    let mut artist = known(&track.artist, "Artista desconocido")
        .map(str::to_owned)
        .unwrap_or_default();
    // Si el título empieza por «Artista - », quitamos esa parte.
    if let Some((left, right)) = title.split_once(" - ") {
        let (left, right) = (left.trim().to_owned(), right.trim().to_owned());
        if artist.is_empty() || left.eq_ignore_ascii_case(&artist) {
            artist = left;
            title = right;
        }
    }
    (artist, title)
}

/// Quita el número de pista inicial y añadidos como «(Official Video)».
fn clean_title(title: &str) -> String {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn track(artist: &str, title: &str) -> Track {
        Track {
            path: Default::default(),
            title: title.into(),
            artist: artist.into(),
            album: "Álbum desconocido".into(),
            disc: 0,
            number: 0,
            duration_secs: 0,
        }
    }

    #[test]
    fn cleans_youtube_titles() {
        let t = track(
            "GIGI D'AGOSTINO",
            "GIGI D'AGOSTINO - L'AMOUR TOUJOURS ( OFFICIAL VIDEO )",
        );
        assert_eq!(
            search_terms(&t),
            ("GIGI D'AGOSTINO".into(), "L'AMOUR TOUJOURS".into())
        );
        let t = track(
            "Artista desconocido",
            "023 -  Daft Punk - One More Time [Official Audio]",
        );
        assert_eq!(
            search_terms(&t),
            ("Daft Punk".into(), "One More Time".into())
        );
        assert_eq!(clean_title("Canción (Remix)"), "Canción (Remix)");
    }
}

#[cfg(test)]
mod network_tests {
    use super::*;

    /// Consulta los servicios de verdad: `cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn finds_lyrics_and_cover() {
        let lyrics = fetch_lyrics("GIGI D'AGOSTINO", "L'AMOUR TOUJOURS", 242)
            .expect("red")
            .expect("letra");
        assert!(lyrics.len() > 50);
        let cover = fetch_cover(
            "Gigi D'Agostino",
            "L'amour toujours",
            Some("L'amour toujours"),
        )
        .expect("red")
        .expect("carátula");
        println!(
            "letra {} bytes, carátula {} bytes",
            lyrics.len(),
            cover.len()
        );
        assert!(cover.starts_with(&[0xff, 0xd8]), "no es un JPEG");
    }
}
