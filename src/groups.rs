//! Agrupa la lista ya cargada por álbum o artista. No copia canciones:
//! cada grupo solo guarda su nombre, cuántas tiene y el índice de la primera
//! (para la carátula), así que apenas ocupa memoria.

use std::collections::HashMap;

use crate::library::Track;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Album,
    Artist,
    /// Listas .m3u: la pertenencia va por archivo, no por etiqueta.
    Playlist,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub name: String,
    /// Álbum: su artista (o «Varios artistas»). Artista: vacío.
    pub detail: String,
    pub count: usize,
    /// Índice en la biblioteca de la primera canción del grupo.
    pub first: usize,
}

impl Kind {
    pub fn key(self, track: &Track) -> &str {
        match self {
            Kind::Album => &track.album,
            Kind::Artist => &track.artist,
            Kind::Playlist => "",
        }
    }
}

pub fn build<'a>(kind: Kind, tracks: impl Iterator<Item = &'a Track>) -> Vec<Group> {
    let mut index: HashMap<&str, usize> = HashMap::new();
    let mut groups: Vec<Group> = Vec::new();
    for (i, track) in tracks.enumerate() {
        let key = kind.key(track);
        match index.get(key) {
            Some(&g) => {
                let group = &mut groups[g];
                group.count += 1;
                if kind == Kind::Album && group.detail != track.artist {
                    group.detail = "Varios artistas".into();
                }
            }
            None => {
                index.insert(key, groups.len());
                groups.push(Group {
                    name: key.to_owned(),
                    detail: match kind {
                        Kind::Album => track.artist.clone(),
                        _ => String::new(),
                    },
                    count: 1,
                    first: i,
                });
            }
        }
    }
    groups.sort_by_cached_key(|g| g.name.to_lowercase());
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
        }
    }

    #[test]
    fn groups_by_album_and_artist() {
        let tracks = [track("B", "Uno"), track("A", "dos"), track("A", "Uno")];
        let albums = build(Kind::Album, tracks.iter());
        assert_eq!(albums.len(), 2);
        assert_eq!(albums[0].name, "dos");
        assert_eq!(albums[1].count, 2);
        assert_eq!(albums[1].detail, "Varios artistas");
        assert_eq!(albums[1].first, 0);

        let artists = build(Kind::Artist, tracks.iter());
        let names: Vec<_> = artists.iter().map(|g| (g.name.as_str(), g.count)).collect();
        assert_eq!(names, [("A", 2), ("B", 1)]);
    }
}
