//! Colores de la app: fondo blanco minimalista, un color de acento a elegir
//! (monocromo, rosa…) y modo claro/oscuro. Todo es CSS de GTK sobre las
//! variables de libadwaita, así que no cuesta memoria.

use std::cell::RefCell;
use std::path::PathBuf;

use gtk::{gdk, glib};

/// Colores de un tema en un modo (claro u oscuro).
pub struct Palette {
    /// Fondo de la ventana, listas y barra superior.
    pub bg: &'static str,
    /// Superficies: barra inferior, hoja «Reproduciendo ahora», menús.
    pub surface: &'static str,
    /// Texto.
    pub fg: &'static str,
    /// Acento: botón de reproducir, barra de progreso, línea actual.
    pub accent: &'static str,
    /// Texto sobre el acento.
    pub on_accent: &'static str,
}

/// Temas fijos: (id guardado, nombre, claro, oscuro). El primero es el de
/// por defecto. Cada uno tiñe toda la ventana, no solo el acento.
pub const THEMES: &[(&str, &str, Palette, Palette)] = &[
    (
        "mono",
        "Blanco",
        Palette {
            bg: "#ffffff",
            surface: "#f5f5f5",
            fg: "#1c1c1c",
            accent: "#1c1c1c",
            on_accent: "#ffffff",
        },
        Palette {
            bg: "#1c1c1c",
            surface: "#262626",
            fg: "#f2f2f2",
            accent: "#f2f2f2",
            on_accent: "#1c1c1c",
        },
    ),
    (
        "rosa",
        "Rosa",
        Palette {
            bg: "#fdeef4",
            surface: "#f9dce8",
            fg: "#3d1a28",
            accent: "#d6336c",
            on_accent: "#ffffff",
        },
        Palette {
            bg: "#2a1820",
            surface: "#3a2230",
            fg: "#fbe4ee",
            accent: "#f06ba0",
            on_accent: "#2a1820",
        },
    ),
    (
        "orquidea",
        "Orquídea",
        Palette {
            bg: "#fbeff5",
            surface: "#f5dce9",
            fg: "#3a1a2b",
            accent: "#d56199",
            on_accent: "#ffffff",
        },
        Palette {
            bg: "#2b1a23",
            surface: "#3b2431",
            fg: "#fae6f0",
            accent: "#e488b6",
            on_accent: "#2b1a23",
        },
    ),
    (
        "morado",
        "Lavanda",
        Palette {
            bg: "#f3eefc",
            surface: "#e7dcf8",
            fg: "#2a1a40",
            accent: "#7e4bc4",
            on_accent: "#ffffff",
        },
        Palette {
            bg: "#211a2e",
            surface: "#2e2442",
            fg: "#ece4fa",
            accent: "#b08af0",
            on_accent: "#211a2e",
        },
    ),
    (
        "azul",
        "Azul",
        Palette {
            bg: "#edf4fd",
            surface: "#dbe8fb",
            fg: "#14273f",
            accent: "#2f6fd1",
            on_accent: "#ffffff",
        },
        Palette {
            bg: "#16202e",
            surface: "#1f2d40",
            fg: "#e2ecfa",
            accent: "#6aa6f5",
            on_accent: "#16202e",
        },
    ),
    (
        "verde",
        "Menta",
        Palette {
            bg: "#edf7f0",
            surface: "#dbefe1",
            fg: "#16301d",
            accent: "#2f8a46",
            on_accent: "#ffffff",
        },
        Palette {
            bg: "#17241b",
            surface: "#203326",
            fg: "#e1f3e6",
            accent: "#66c784",
            on_accent: "#17241b",
        },
    ),
];

/// Temas que toman el color de la carátula que suena: (id, nombre).
/// «cancion» pinta el reproductor (y la barra inferior); «cancion-app»,
/// toda la app.
pub const SONG_THEMES: &[(&str, &str)] = &[
    ("cancion", "Color de la canción (reproductor)"),
    ("cancion-app", "Color de la canción (toda la app)"),
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Scheme {
    System,
    Light,
    Dark,
}

impl Scheme {
    pub fn id(self) -> &'static str {
        match self {
            Scheme::System => "sistema",
            Scheme::Light => "claro",
            Scheme::Dark => "oscuro",
        }
    }

    pub fn from_id(id: &str) -> Self {
        match id {
            "claro" => Scheme::Light,
            "oscuro" => Scheme::Dark,
            _ => Scheme::System,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Theme {
    pub accent: String,
    pub scheme: Scheme,
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            accent: "mono".into(),
            scheme: Scheme::System,
        }
    }
}

impl Theme {
    pub fn parse(text: &str) -> Self {
        let mut t = Theme::default();
        for line in text.lines() {
            match line.split_once('=') {
                Some(("accent", v))
                    if THEMES.iter().any(|t| t.0 == v.trim())
                        || SONG_THEMES.iter().any(|t| t.0 == v.trim()) =>
                {
                    t.accent = v.trim().into()
                }
                Some(("scheme", v)) => t.scheme = Scheme::from_id(v.trim()),
                _ => {}
            }
        }
        t
    }

    pub fn serialize(&self) -> String {
        format!("accent={}\nscheme={}\n", self.accent, self.scheme.id())
    }

    /// CSS para este tema. `dark`: si el modo oscuro está activo ahora.
    pub fn css(&self, dark: bool) -> String {
        let theme = THEMES
            .iter()
            .find(|t| t.0 == self.accent)
            .unwrap_or(&THEMES[0]);
        let Palette {
            bg,
            surface,
            fg,
            accent,
            on_accent,
        } = if dark { &theme.3 } else { &theme.2 };
        format!(
            ":root {{\n\
             --window-bg-color: {bg}; --window-fg-color: {fg};\n\
             --view-bg-color: {bg}; --view-fg-color: {fg};\n\
             --headerbar-bg-color: {bg}; --headerbar-fg-color: {fg};\n\
             --headerbar-backdrop-color: {bg}; --headerbar-shade-color: transparent;\n\
             --sidebar-bg-color: {bg}; --sidebar-fg-color: {fg};\n\
             --sheet-bg-color: {surface}; --sheet-fg-color: {fg};\n\
             --dialog-bg-color: {surface}; --dialog-fg-color: {fg};\n\
             --popover-bg-color: {surface}; --popover-fg-color: {fg};\n\
             --card-bg-color: {surface}; --card-fg-color: {fg};\n\
             --accent-bg-color: {accent}; --accent-fg-color: {on_accent};\n\
             --accent-color: {accent};\n\
             }}\n"
        )
    }
}

/// Color de fondo para una canción a partir del color medio de su carátula
/// (RGB 0–255): mismo tono, saturado y oscuro para que el texto blanco y el
/// negro se lean bien encima.
pub fn song_background(rgb: [f64; 3]) -> [u8; 3] {
    let [r, g, b] = rgb.map(|c| c / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    let d = max - min;
    let (h, s) = if d < 1e-6 {
        (0.0, 0.0)
    } else {
        let s = d / (1.0 - (2.0 * l - 1.0).abs());
        let h = if max == r {
            ((g - b) / d).rem_euclid(6.0)
        } else if max == g {
            (b - r) / d + 2.0
        } else {
            (r - g) / d + 4.0
        };
        (h * 60.0, s)
    };
    // Gris si la carátula es casi gris; si no, color vivo.
    let s = if s < 0.12 {
        s
    } else {
        (s * 1.2).clamp(0.4, 0.8)
    };
    hsl_to_rgb(h, s, 0.36)
}

fn hsl_to_rgb(h: f64, s: f64, l: f64) -> [u8; 3] {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((h / 60.0).rem_euclid(2.0) - 1.0).abs());
    let m = l - c / 2.0;
    let (r, g, b) = match (h / 60.0) as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    [r, g, b].map(|v| ((v + m) * 255.0).round().clamp(0.0, 255.0) as u8)
}

/// CSS del modo «color de la canción». Vacío si el tema no es de canción.
pub fn song_css(accent: &str, color: [u8; 3]) -> String {
    let whole_app = match accent {
        "cancion" => false,
        "cancion-app" => true,
        _ => return String::new(),
    };
    let [r, g, b] = color;
    let c = format!("#{r:02x}{g:02x}{b:02x}");
    let [dr, dg, db] = color.map(|v| (v as f64 * 0.8) as u8);
    let dark = format!("#{dr:02x}{dg:02x}{db:02x}");
    let mut css = format!(
        ".now-page, .karaoke, .bottom-bar {{\n\
         background-color: {c}; color: #ffffff;\n\
         --window-fg-color: #ffffff; --view-fg-color: #ffffff; --headerbar-fg-color: #ffffff;\n\
         --accent-bg-color: #ffffff; --accent-fg-color: {c}; --accent-color: #ffffff;\n\
         transition: background-color 500ms;\n\
         }}\n\
         .now-page headerbar {{ background: none; box-shadow: none; color: #ffffff; }}\n\
         .now-page .lyric {{ color: rgba(0,0,0,0.82); opacity: 1; }}\n\
         .now-page .lyric.sung {{ color: rgba(255,255,255,0.55); }}\n\
         .now-page .lyric.current {{ color: #ffffff; }}\n\
         .karaoke .karaoke-side {{ color: rgba(255,255,255,0.55); opacity: 1; }}\n\
         .karaoke .karaoke-next {{ color: rgba(0,0,0,0.82); opacity: 1; }}\n\
         .karaoke .karaoke-current {{ color: #ffffff; }}\n"
    );
    if whole_app {
        css.push_str(&format!(
            ":root {{\n\
             --window-bg-color: {c}; --window-fg-color: #ffffff;\n\
             --view-bg-color: {c}; --view-fg-color: #ffffff;\n\
             --headerbar-bg-color: {c}; --headerbar-fg-color: #ffffff;\n\
             --headerbar-backdrop-color: {c}; --headerbar-shade-color: transparent;\n\
             --sidebar-bg-color: {c}; --sidebar-fg-color: #ffffff;\n\
             --popover-bg-color: {dark}; --popover-fg-color: #ffffff;\n\
             --dialog-bg-color: {dark}; --dialog-fg-color: #ffffff;\n\
             --card-bg-color: {dark}; --card-fg-color: #ffffff;\n\
             --accent-bg-color: #ffffff; --accent-fg-color: {c}; --accent-color: #ffffff;\n\
             }}\n\
             window.background {{ transition: background-color 500ms; }}\n"
        ));
    }
    css
}

fn config_file() -> PathBuf {
    glib::user_config_dir()
        .join("opensourcemusic")
        .join("theme")
}

pub fn load() -> Theme {
    std::fs::read_to_string(config_file())
        .map(|s| Theme::parse(&s))
        .unwrap_or_default()
}

fn save(theme: &Theme) {
    let file = config_file();
    let result = file
        .parent()
        .map(std::fs::create_dir_all)
        .unwrap_or(Ok(()))
        .and_then(|_| std::fs::write(&file, theme.serialize()));
    if let Err(e) = result {
        eprintln!("No se pudo guardar el tema: {e}");
    }
}

/// Color de la canción si no tiene carátula.
const NO_COVER: [u8; 3] = [0x3a, 0x3a, 0x3a];

thread_local! {
    static CURRENT: RefCell<Option<(gtk::CssProvider, Theme)>> = const { RefCell::new(None) };
    static SONG: RefCell<Option<(gtk::CssProvider, [u8; 3])>> = const { RefCell::new(None) };
}

/// Cambia el color de la canción que suena (`None`: sin carátula).
pub fn set_song_color(rgb: Option<[f64; 3]>) {
    let color = rgb.map_or(NO_COVER, song_background);
    SONG.with_borrow_mut(|s| {
        if let Some(s) = s {
            s.1 = color;
        }
    });
    refresh_song();
}

fn refresh_song() {
    let accent = current().accent;
    SONG.with_borrow(|s| {
        if let Some((provider, color)) = s {
            provider.load_from_string(&song_css(&accent, *color));
        }
    });
}

/// Carga el tema guardado y lo vuelve a pintar si cambia el modo oscuro.
pub fn init() {
    let provider = gtk::CssProvider::new();
    gtk::style_context_add_provider_for_display(
        &gdk::Display::default().expect("Sin pantalla"),
        &provider,
        // Por encima de libadwaita y por debajo del CSS propio de la app.
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION - 1,
    );
    CURRENT.with_borrow_mut(|c| *c = Some((provider, load())));
    // Por encima del CSS propio de la app (que colorea la letra).
    let song = gtk::CssProvider::new();
    gtk::style_context_add_provider_for_display(
        &gdk::Display::default().expect("Sin pantalla"),
        &song,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 1,
    );
    SONG.with_borrow_mut(|s| *s = Some((song, NO_COVER)));
    adw::StyleManager::default().connect_dark_notify(|_| refresh());
    refresh();
}

pub fn current() -> Theme {
    CURRENT.with_borrow(|c| c.as_ref().map(|c| c.1.clone()).unwrap_or_default())
}

pub fn set(theme: Theme) {
    save(&theme);
    CURRENT.with_borrow_mut(|c| {
        if let Some(c) = c {
            c.1 = theme;
        }
    });
    refresh();
}

fn refresh() {
    let Some((provider, theme)) = CURRENT.with_borrow(|c| c.clone()) else {
        return;
    };
    let manager = adw::StyleManager::default();
    manager.set_color_scheme(match theme.scheme {
        Scheme::System => adw::ColorScheme::Default,
        Scheme::Light => adw::ColorScheme::ForceLight,
        Scheme::Dark => adw::ColorScheme::ForceDark,
    });
    provider.load_from_string(&theme.css(manager.is_dark()));
    refresh_song();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let t = Theme {
            accent: "rosa".into(),
            scheme: Scheme::Dark,
        };
        assert_eq!(Theme::parse(&t.serialize()), t);
    }

    #[test]
    fn unknown_values_fall_back() {
        let t = Theme::parse("accent=fucsia\nscheme=raro\n");
        assert_eq!(t, Theme::default());
    }

    #[test]
    fn css_per_theme() {
        let mut t = Theme::default();
        assert!(t.css(false).contains("--window-bg-color: #ffffff"));
        t.accent = "rosa".into();
        assert!(t.css(false).contains("--window-bg-color: #fdeef4"));
        assert!(t.css(true).contains("--window-bg-color: #2a1820"));
        t.accent = "sistema".into();
        assert!(t.css(false).contains("#ffffff"));
    }

    #[test]
    fn old_values_fall_back() {
        assert_eq!(Theme::parse("accent=sistema\n").accent, "mono");
        assert_eq!(Theme::parse("accent=naranja\n").accent, "mono");
    }

    #[test]
    fn song_background_is_vivid_and_dark() {
        // Verde oliva apagado → verde vivo y oscuro.
        let [r, g, b] = song_background([120.0, 140.0, 60.0]);
        assert!(g > r && g > b, "{r} {g} {b}");
        let l = (r.max(g).max(b) as u32 + r.min(g).min(b) as u32) / 2;
        assert!((80..105).contains(&l), "{l}");
        // Gris sigue gris.
        let [r, g, b] = song_background([128.0, 128.0, 128.0]);
        assert!(r == g && g == b);
    }

    #[test]
    fn song_css_only_for_song_themes() {
        assert!(song_css("mono", [1, 2, 3]).is_empty());
        let player = song_css("cancion", [0x11, 0x22, 0x33]);
        assert!(player.contains("#112233") && !player.contains(":root"));
        assert!(song_css("cancion-app", [1, 2, 3]).contains(":root"));
        assert_eq!(Theme::parse("accent=cancion-app\n").accent, "cancion-app");
    }
}
