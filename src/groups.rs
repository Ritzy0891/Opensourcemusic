//! Agrupa la lista ya cargada por álbum o artista. No copia canciones:
//! cada grupo solo guarda su nombre, cuántas tiene y el índice de la primera
//! (para la carátula), así que apenas ocupa memoria.

use std::collections::HashMap;

use crate::library::{Track, primary_artist};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Album,
    Artist,
    /// Listas .m3u: la pertenencia va por archivo, no por etiqueta.
    Playlist,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    /// Clave de agrupación (minúsculas; ver [`key`]).
    pub key: String,
    pub name: String,
    /// Álbum: su artista (o «Varios artistas»). Artista: vacío.
    pub detail: String,
    pub count: usize,
    /// Índice en la biblioteca de la primera canción del grupo.
    pub first: usize,
}

/// Clave de agrupación: sin distinguir mayúsculas; los artistas por su
/// primer nombre («TV Girl, George Clanton» → «tv girl»); los álbumes junto a
/// su artista, salvo el grupo de canciones sin álbum.
pub fn key(kind: Kind, track: &Track) -> String {
    let artist = primary_artist(&track.artist).to_lowercase();
    match kind {
        Kind::Artist => artist,
        Kind::Album if track.album == UNKNOWN_ALBUM => String::new(),
        Kind::Album => format!("{}\u{1f}{artist}", track.album.to_lowercase()),
        Kind::Playlist => String::new(),
    }
}

const UNKNOWN_ALBUM: &str = "Álbum desconocido";

pub fn build<'a>(kind: Kind, tracks: impl Iterator<Item = &'a Track>) -> Vec<Group> {
    let mut index: HashMap<String, usize> = HashMap::new();
    let mut groups: Vec<Group> = Vec::new();
    for (i, track) in tracks.enumerate() {
        let key = key(kind, track);
        let artist = primary_artist(&track.artist);
        match index.get(&key) {
            Some(&g) => {
                let group = &mut groups[g];
                group.count += 1;
                if kind == Kind::Album
                    && !group.key.is_empty()
                    && !group.detail.eq_ignore_ascii_case(artist)
                {
                    group.detail = "Varios artistas".into();
                }
            }
            None => {
                index.insert(key.clone(), groups.len());
                let (name, detail) = match kind {
                    Kind::Album if key.is_empty() => ("Sin álbum".to_owned(), String::new()),
                    Kind::Album => (track.album.clone(), artist.to_owned()),
                    _ => (artist.to_owned(), String::new()),
                };
                groups.push(Group {
                    key,
                    name,
                    detail,
                    count: 1,
                    first: i,
                });
            }
        }
    }
    // Por nombre; «Sin álbum» al final.
    groups.sort_by_cached_key(|g| (g.key.is_empty(), g.name.to_lowercase()));
    groups
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(artist: &str, album: &str) -> Track {
        Track {
            path: Default::default(),
            title: String::new(),
            artist: artist.into(),
            album: album.into(),
            disc: 0,
            number: 0,
            duration_secs: 0,
            added: 0,
        }
    }

    #[test]
    fn groups_by_album_and_artist() {
        let tracks = [
            track("PinkPantheress", "Uno"),
            track("Pinkpantheress", "uno"),
            track("TV Girl, George Clanton", "French Exit"),
            track("TV Girl", "Álbum desconocido"),
        ];
        let albums = build(Kind::Album, tracks.iter());
        let names: Vec<_> = albums.iter().map(|g| (g.name.as_str(), g.count)).collect();
        assert_eq!(names, [("French Exit", 1), ("Uno", 2), ("Sin álbum", 1)]);
        assert_eq!(albums[1].detail, "PinkPantheress");

        let artists = build(Kind::Artist, tracks.iter());
        let names: Vec<_> = artists.iter().map(|g| (g.name.as_str(), g.count)).collect();
        assert_eq!(names, [("PinkPantheress", 2), ("TV Girl", 2)]);
    }
}
