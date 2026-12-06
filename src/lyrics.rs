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
    // Subtítulos al lado (p. ej. «canción.es.srt» de yt-dlp).
    if let Some(text) = sibling_subtitles(audio) {
        let lines = parse_subtitles(&text);
        if !lines.is_empty() {
            return lines;
        }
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

fn sibling_subtitles(audio: &Path) -> Option<String> {
    let stem = audio.file_stem()?.to_str()?;
    let mut found: Vec<_> = std::fs::read_dir(audio.parent()?)
        .ok()?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("");
            name.starts_with(stem)
                && name[stem.len()..].starts_with('.')
                && (ext.eq_ignore_ascii_case("srt") || ext.eq_ignore_ascii_case("vtt"))
        })
        .collect();
    found.sort();
    found.iter().find_map(|p| std::fs::read_to_string(p).ok())
}

/// Subtítulos SRT o WebVTT → líneas con tiempo de inicio.
pub fn parse_subtitles(text: &str) -> Vec<Line> {
    let mut lines = Vec::new();
    let mut current: Option<(f64, Vec<String>)> = None;
    let flush = |cur: &mut Option<(f64, Vec<String>)>, lines: &mut Vec<Line>| {
        if let Some((time, parts)) = cur.take() {
            let text = strip_tags(&parts.join(" "));
            if !text.is_empty() && lines.last().is_none_or(|l: &Line| l.text != text) {
                lines.push(Line {
                    time: Some(time),
                    text,
                    words: Vec::new(),
                });
            }
        }
    };
    for raw in text.lines() {
        let line = raw.trim().trim_start_matches('\u{feff}');
        if let Some((start, _)) = line.split_once("-->") {
            flush(&mut current, &mut lines);
            current = subtitle_time(start.trim()).map(|t| (t, Vec::new()));
        } else if line.is_empty() {
            flush(&mut current, &mut lines);
        } else if let Some((_, parts)) = current.as_mut() {
            parts.push(line.to_owned());
        }
    }
    flush(&mut current, &mut lines);
    lines
}

/// `HH:MM:SS,mmm`, `HH:MM:SS.mmm` o `MM:SS.mmm` → segundos.
fn subtitle_time(s: &str) -> Option<f64> {
    let s = s.replace(',', ".");
    let parts: Vec<&str> = s.split(':').collect();
    let (h, m, sec) = match parts.as_slice() {
        [h, m, sec] => (h.parse::<f64>().ok()?, m.parse::<f64>().ok()?, *sec),
        [m, sec] => (0.0, m.parse::<f64>().ok()?, *sec),
        _ => return None,
    };
    let sec: f64 = sec.split_whitespace().next()?.parse().ok()?;
    Some(h * 3600.0 + m * 60.0 + sec)
}

fn strip_tags(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_tag = false;
    for c in s.chars() {
        match c {
            '<' => in_tag = true,
            '>' if in_tag => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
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
    fn parses_srt_and_vtt() {
        let srt = "1\n00:00:12,500 --> 00:00:14,000\nHola <i>mundo</i>\n\n2\n00:01:02,000 --> 00:01:04,000\nAdiós\nya\n";
        let lines = parse_subtitles(srt);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].time, Some(12.5));
        assert_eq!(lines[0].text, "Hola mundo");
        assert_eq!(lines[1].text, "Adiós ya");
        let vtt =
            "WEBVTT\n\n00:05.000 --> 00:07.000 align:start\nUna\n\n00:07.000 --> 00:08.000\nUna\n";
        let lines = parse_subtitles(vtt);
        assert_eq!(lines.len(), 1, "las repetidas seguidas se juntan");
        assert_eq!(lines[0].time, Some(5.0));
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
