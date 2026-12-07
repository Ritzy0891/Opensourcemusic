//! Estado que se recuerda entre sesiones: canción, posición, aleatorio y
//! repetir. Se guarda como texto simple en ~/.local/state/opensourcemusic.

use std::path::PathBuf;

use gtk::glib;

use crate::queue::Repeat;

#[derive(Debug, PartialEq)]
pub struct State {
    pub track: Option<PathBuf>,
    pub position: f64,
    pub shuffle: bool,
    pub repeat: Repeat,
    pub volume: f64,
}

impl Default for State {
    fn default() -> Self {
        Self {
            track: None,
            position: 0.0,
            shuffle: false,
            repeat: Repeat::Off,
            volume: 1.0,
        }
    }
}

#[cfg(windows)]
fn file() -> PathBuf {
    // %LOCALAPPDATA%\opensourcemusic\state
    glib::user_data_dir().join("opensourcemusic").join("state")
}

#[cfg(not(windows))]
fn file() -> PathBuf {
    // XDG_STATE_HOME o, por defecto, ~/.local/state.
    std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| glib::home_dir().join(".local/state"))
        .join("opensourcemusic")
        .join("state")
}

pub fn load() -> State {
    std::fs::read_to_string(file())
        .map(|s| parse(&s))
        .unwrap_or_default()
}

pub fn save(state: &State) {
    let path = file();
    let result = path
        .parent()
        .map(std::fs::create_dir_all)
        .unwrap_or(Ok(()))
        .and_then(|_| std::fs::write(&path, serialize(state)));
    if let Err(e) = result {
        eprintln!("No se pudo guardar el estado: {e}");
    }
}

fn serialize(state: &State) -> String {
    let mut out = String::new();
    if let Some(t) = &state.track {
        out.push_str(&format!("track={}\n", t.display()));
    }
    let repeat = match state.repeat {
        Repeat::Off => "off",
        Repeat::All => "all",
        Repeat::One => "one",
    };
    out.push_str(&format!(
        "position={:.1}\nshuffle={}\nrepeat={repeat}\nvolume={:.2}\n",
        state.position, state.shuffle, state.volume
    ));
    out
}

fn parse(text: &str) -> State {
    let mut state = State::default();
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        match key {
            "track" => state.track = Some(PathBuf::from(value)),
            "position" => state.position = value.parse().unwrap_or(0.0),
            "shuffle" => state.shuffle = value == "true",
            "volume" => state.volume = value.parse::<f64>().unwrap_or(1.0).clamp(0.0, 1.0),
            "repeat" => {
                state.repeat = match value {
                    "all" => Repeat::All,
                    "one" => Repeat::One,
                    _ => Repeat::Off,
                }
            }
            _ => {}
        }
    }
    state
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let state = State {
            track: Some(PathBuf::from("/home/a/Music/Playlist pc/x = y.wav")),
            position: 83.4,
            shuffle: true,
            repeat: Repeat::One,
            volume: 0.5,
        };
        assert_eq!(parse(&serialize(&state)), state);
    }
}
