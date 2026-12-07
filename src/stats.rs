//! Conteo local de reproducciones para la pestaña Top. Nada sale del equipo.
//! Cada escucha añade una línea «segundos_unix<TAB>ruta» a un archivo de
//! texto; el ranking se calcula solo al abrir la pestaña.

use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};

use gtk::glib;

fn file() -> PathBuf {
    glib::user_data_dir().join("opensourcemusic").join("plays")
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Cuenta una escucha de `track`.
pub fn record(track: &Path) {
    let path = file();
    let result = path
        .parent()
        .map(std::fs::create_dir_all)
        .unwrap_or(Ok(()))
        .and_then(|_| {
            std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&path)
        })
        .and_then(|mut f| writeln!(f, "{}\t{}", now(), track.display()));
    if let Err(e) = result {
        eprintln!("No se pudo guardar la escucha: {e}");
    }
}

/// Escuchas de cada canción desde siempre.
pub fn counts() -> HashMap<PathBuf, usize> {
    top(None, usize::MAX).into_iter().collect()
}

/// Las más escuchadas en los últimos `days` días (todas si es `None`).
pub fn top(days: Option<u64>, limit: usize) -> Vec<(PathBuf, usize)> {
    let text = std::fs::read_to_string(file()).unwrap_or_default();
    let since = days.map(|d| now().saturating_sub(d * 86_400));
    rank(&text, since, limit)
}

fn rank(text: &str, since: Option<u64>, limit: usize) -> Vec<(PathBuf, usize)> {
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for line in text.lines() {
        let Some((ts, path)) = line.split_once('\t') else {
            continue;
        };
        let recent = match (since, ts.parse::<u64>()) {
            (Some(since), Ok(ts)) => ts >= since,
            (None, _) => true,
            _ => false,
        };
        if recent {
            *counts.entry(path).or_default() += 1;
        }
    }
    let mut ranked: Vec<_> = counts.into_iter().collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    ranked
        .into_iter()
        .take(limit)
        .map(|(p, n)| (PathBuf::from(p), n))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranks_by_count_within_period() {
        let text = "100\t/a\n200\t/b\n300\t/b\n50\t/c\n50\t/c\n50\t/c\nbasura\n";
        let all = rank(text, None, 10);
        assert_eq!(all[0], (PathBuf::from("/c"), 3));
        assert_eq!(all[1], (PathBuf::from("/b"), 2));
        let recent = rank(text, Some(150), 10);
        assert_eq!(recent, vec![(PathBuf::from("/b"), 2)]);
        assert_eq!(rank(text, None, 1).len(), 1);
    }
}
