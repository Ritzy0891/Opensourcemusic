//! Letras sincronizadas en formato LRC (también «enhanced LRC», por ahora
//! sin la sincronía por palabra).

use std::path::Path;

use lofty::prelude::*;
use lofty::tag::ItemKey;

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    /// Segundos desde el inicio; `None` si la letra no está sincronizada.
    pub time: Option<f64>,
    pub text: String,
    /// Sincronía por palabra (enhanced LRC); vacío si la línea no la trae.
    pub words: Vec<Word>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Word {
    pub time: f64,
    pub text: String,
}

/// Busca la letra de una canción: primero un `.lrc` con el mismo nombre al
/// lado del archivo y, si no hay, la letra incrustada en las etiquetas.
pub fn load(audio: &Path) -> Vec<Line> {
    if let Ok(text) = std::fs::read_to_string(audio.with_extension("lrc")) {
        return parse(&text);
    }
    let options = lofty::config::ParseOptions::new()
        .read_properties(false)
        .read_cover_art(false);
    lofty::probe::Probe::open(audio)
        .and_then(|p| p.options(options).read())
        .ok()
        .and_then(|file| {
            file.tags()
                .iter()
                .find_map(|t| t.get_string(ItemKey::Lyrics).map(parse))
        })
        .unwrap_or_default()
}

pub fn parse(text: &str) -> Vec<Line> {
    let mut offset = 0.0;
    let mut timed = Vec::new();
    let mut plain = Vec::new();

    for raw in text.lines() {
        let mut rest = raw.trim();
        let mut times = Vec::new();
        while let Some(tag) = rest.strip_prefix('[').and_then(|r| r.split_once(']')) {
            let (inside, after) = tag;
            if let Some(t) = parse_time(inside) {
                times.push(t);
            } else if let Some(ms) = inside.strip_prefix("offset:") {
                // Un offset positivo adelanta la letra.
                offset = ms.trim().parse::<f64>().unwrap_or(0.0) / 1000.0;
            }
            rest = after.trim_start();
        }
        let text = strip_word_times(rest);
        if times.is_empty() {
            if !raw.trim_start().starts_with('[') {
                plain.push(Line {
                    time: None,
                    text,
                    words: Vec::new(),
                });
            }
        } else {
            for t in times {
                timed.push(Line {
                    time: Some(t),
                    text: text.clone(),
                    words: word_times(rest, t),
                });
            }
        }
    }

    if timed.is_empty() {
        // Letra sin sincronizar: quitamos líneas vacías del principio y final.
        while plain.first().is_some_and(|l| l.text.is_empty()) {
            plain.remove(0);
        }
        while plain.last().is_some_and(|l| l.text.is_empty()) {
            plain.pop();
        }
        return plain;
    }
    for line in &mut timed {
        line.time = line.time.map(|t| (t - offset).max(0.0));
        for word in &mut line.words {
            word.time = (word.time - offset).max(0.0);
        }
    }
    timed.sort_by(|a, b| a.time.partial_cmp(&b.time).unwrap());
    timed
}

/// `mm:ss`, `mm:ss.xx` o `mm:ss:xx` → segundos.
fn parse_time(s: &str) -> Option<f64> {
    let (min, sec) = s.split_once(':')?;
    let min: u32 = min.trim().parse().ok()?;
    let sec: f64 = sec.trim().replacen(':', ".", 1).parse().ok()?;
    Some(min as f64 * 60.0 + sec)
}

/// Palabras con su tiempo a partir de las marcas `<mm:ss.xx>`. El texto
/// anterior a la primera marca empieza con la línea (`line_time`).
fn word_times(s: &str, line_time: f64) -> Vec<Word> {
    let mut words = Vec::new();
    if !s.contains('<') {
        return words;
    }
    let mut time = line_time;
    let mut rest = s;
    loop {
        let tag = rest.find('<').and_then(|start| {
            let end = rest[start..].find('>')? + start;
            parse_time(&rest[start + 1..end]).map(|t| (start, end, t))
        });
        let chunk = tag.map_or(rest, |(start, _, _)| &rest[..start]);
        let text = chunk.split_whitespace().collect::<Vec<_>>().join(" ");
        if !text.is_empty() {
            words.push(Word { time, text });
        }
        let Some((_, end, t)) = tag else { break };
        rest = &rest[end + 1..];
        time = t;
    }
    words
}

/// Quita las marcas por palabra `<mm:ss.xx>` del enhanced LRC.
fn strip_word_times(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(start) = rest.find('<') {
        match rest[start..].find('>') {
            Some(end) if parse_time(&rest[start + 1..start + end]).is_some() => {
                out.push_str(&rest[..start]);
                rest = &rest[start + end + 1..];
            }
            _ => {
                out.push_str(&rest[..=start]);
                rest = &rest[start + 1..];
            }
        }
    }
    out.push_str(rest);
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_basic_and_repeated_times() {
        let lines = parse("[ar:Alguien]\n[00:12.50]Hola\n[00:05.00][00:20.00]Coro\n");
        let times: Vec<_> = lines.iter().map(|l| l.time.unwrap()).collect();
        assert_eq!(times, vec![5.0, 12.5, 20.0]);
        assert_eq!(lines[1].text, "Hola");
        assert_eq!(lines[2].text, "Coro");
    }

    #[test]
    fn strips_enhanced_word_times() {
        let lines = parse("[00:01.00]<00:01.00>Una <00:01.50>línea <00:02.00>");
        assert_eq!(lines[0].text, "Una línea");
    }

    #[test]
    fn keeps_word_times() {
        let lines = parse("[00:01.00]Hola <00:01.50>mundo <00:02.00>cruel");
        let words: Vec<_> = lines[0]
            .words
            .iter()
            .map(|w| (w.time, w.text.as_str()))
            .collect();
        assert_eq!(words, [(1.0, "Hola"), (1.5, "mundo"), (2.0, "cruel")]);
        assert!(parse("[00:01.00]sin marcas")[0].words.is_empty());
    }

    #[test]
    fn applies_offset() {
        let lines = parse("[offset:+500]\n[00:10.00]x");
        assert_eq!(lines[0].time, Some(9.5));
    }

    #[test]
    fn unsynced_text() {
        let lines = parse("\nPrimera\nSegunda\n\n");
        assert_eq!(lines.len(), 2);
        assert!(lines.iter().all(|l| l.time.is_none()));
    }
}
