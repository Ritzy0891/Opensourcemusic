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
                Some(("accent", v)) if THEMES.iter().any(|t| t.0 == v.trim()) => {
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

thread_local! {
    static CURRENT: RefCell<Option<(gtk::CssProvider, Theme)>> = const { RefCell::new(None) };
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
}
