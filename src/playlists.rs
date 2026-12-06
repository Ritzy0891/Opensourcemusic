//! Listas de reproducción .m3u / .m3u8 que haya dentro de la carpeta de
//! música. Solo se leen; las rutas pueden ser relativas, absolutas o file://.

use std::path::{Path, PathBuf};

use gtk::glib;

#[derive(Clone, Debug)]
pub struct Playlist {
    pub name: String,
    pub paths: Vec<PathBuf>,
}

pub fn find(dir: &Path) -> Vec<Playlist> {
    let mut lists: Vec<Playlist> = walkdir::WalkDir::new(dir)
        .follow_links(true)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|e| {
            e.file_type().is_file()
                && e.path()
                    .extension()
                    .and_then(|x| x.to_str())
                    .is_some_and(|x| {
                        x.eq_ignore_ascii_case("m3u") || x.eq_ignore_ascii_case("m3u8")
                    })
        })
        .filter_map(|e| {
            let text = std::fs::read(e.path()).ok()?;
            let text = String::from_utf8_lossy(&text);
            let base = e.path().parent()?;
            Some(Playlist {
                name: e.path().file_stem()?.to_string_lossy().into_owned(),
                paths: parse(&text, base),
            })
        })
        .collect();
    lists.sort_by_cached_key(|p| p.name.to_lowercase());
    lists
}

pub fn parse(text: &str, base: &Path) -> Vec<PathBuf> {
    text.lines()
        .map(|l| l.trim().trim_start_matches('\u{feff}'))
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .filter_map(|l| {
            if l.starts_with("file://") {
                return glib::filename_from_uri(l).ok().map(|(p, _)| p);
            }
            if l.contains("://") {
                return None; // Radios y URLs: no son archivos locales.
            }
            // Listas hechas en Windows usan «\».
            let p = PathBuf::from(l.replace('\\', "/"));
            Some(if p.is_absolute() { p } else { base.join(p) })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_relative_absolute_and_uris() {
        let text = "#EXTM3U\n#EXTINF:123,Algo\nsub\\uno.mp3\n/abs/dos.flac\nfile:///x/tres%20b.ogg\nhttp://radio\n\n";
        let paths = parse(text, Path::new("/m"));
        assert_eq!(
            paths,
            [
                PathBuf::from("/m/sub/uno.mp3"),
                PathBuf::from("/abs/dos.flac"),
                PathBuf::from("/x/tres b.ogg"),
            ]
        );
    }
}
