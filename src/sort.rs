//! Orden de la lista de canciones, elegido en el botón de ordenar y
//! guardado en `~/.config/opensourcemusic/sort`.

use std::cmp::Ordering;
use std::collections::HashMap;
use std::path::PathBuf;

use gtk::glib;

use crate::library::Track;

/// (id guardado, nombre en el menú).
pub const MODES: &[(&str, &str)] = &[
    ("artista", "Artista"),
    ("titulo", "Título"),
    ("album", "Álbum"),
    ("duracion", "Duración"),
    ("recientes", "Añadidas recientemente"),
    ("escuchadas", "Más escuchadas"),
];

/// Compara dos canciones según `mode`. `plays`: escuchas por canción (solo
/// para «Más escuchadas»).
pub fn compare(mode: &str, a: &Track, b: &Track, plays: &HashMap<PathBuf, usize>) -> Ordering {
    let lower = |s: &str| s.to_lowercase();
    let by_artist = || {
        (lower(&a.artist), lower(&a.album), a.disc, a.number, &a.path).cmp(&(
            lower(&b.artist),
            lower(&b.album),
            b.disc,
            b.number,
            &b.path,
        ))
    };
    match mode {
        "titulo" => lower(&a.title).cmp(&lower(&b.title)).then_with(by_artist),
        "album" => (lower(&a.album), a.disc, a.number)
            .cmp(&(lower(&b.album), b.disc, b.number))
            .then_with(by_artist),
        "duracion" => a.duration_secs.cmp(&b.duration_secs).then_with(by_artist),
        "recientes" => b.added.cmp(&a.added).then_with(by_artist),
        "escuchadas" => {
            let n = |t: &Track| plays.get(&t.path).copied().unwrap_or(0);
            n(b).cmp(&n(a)).then_with(by_artist)
        }
        _ => by_artist(),
    }
}

fn config_file() -> PathBuf {
    glib::user_config_dir().join("opensourcemusic").join("sort")
}

pub fn load() -> String {
    std::fs::read_to_string(config_file())
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| MODES.iter().any(|m| m.0 == s))
        .unwrap_or_else(|| MODES[0].0.to_owned())
}

pub fn save(mode: &str) {
    let file = config_file();
    let result = file
        .parent()
        .map(std::fs::create_dir_all)
        .unwrap_or(Ok(()))
        .and_then(|_| std::fs::write(&file, mode));
    if let Err(e) = result {
        eprintln!("No se pudo guardar el orden: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(title: &str, artist: &str, album: &str, secs: u64, added: u64) -> Track {
        Track {
            path: PathBuf::from(format!("/m/{title}")),
            title: title.into(),
            artist: artist.into(),
            album: album.into(),
            disc: 0,
            number: 0,
            duration_secs: secs,
            added,
        }
    }

    fn order(mode: &str, plays: &HashMap<PathBuf, usize>) -> Vec<String> {
        let mut v = vec![
            t("b", "Zeta", "Alfa", 300, 1),
            t("a", "Beta", "Gamma", 100, 3),
            t("c", "alfa", "beta", 200, 2),
        ];
        v.sort_by(|x, y| compare(mode, x, y, plays));
        v.into_iter().map(|t| t.title).collect()
    }

    #[test]
    fn modes_sort_as_expected() {
        let none = HashMap::new();
        assert_eq!(order("artista", &none), ["c", "a", "b"]);
        assert_eq!(order("titulo", &none), ["a", "b", "c"]);
        assert_eq!(order("album", &none), ["b", "c", "a"]);
        assert_eq!(order("duracion", &none), ["a", "c", "b"]);
        assert_eq!(order("recientes", &none), ["a", "c", "b"]);
        let plays = HashMap::from([(PathBuf::from("/m/b"), 5), (PathBuf::from("/m/c"), 2)]);
        assert_eq!(order("escuchadas", &plays), ["b", "c", "a"]);
    }
}
