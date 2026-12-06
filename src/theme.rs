//! Colores de la app: fondo blanco minimalista, un color de acento a elegir
//! (monocromo, rosa…) y modo claro/oscuro. Todo es CSS de GTK sobre las
//! variables de libadwaita, así que no cuesta memoria.

use std::cell::RefCell;
use std::path::PathBuf;

use gtk::{gdk, glib};

/// (id guardado, nombre, color de acento). `None` = el acento del sistema.
pub const ACCENTS: &[(&str, &str, Option<&str>)] = &[
    ("mono", "Blanco y negro", None),
    ("rosa", "Rosa", Some("#e0609a")),
    ("morado", "Morado", Some("#9141ac")),
    ("azul", "Azul", Some("#3584e4")),
    ("verde", "Verde", Some("#3a944a")),
    ("naranja", "Naranja", Some("#ed5b00")),
    ("sistema", "Color de GNOME", None),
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
                Some(("accent", v)) if ACCENTS.iter().any(|a| a.0 == v.trim()) => {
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
        let mut css = String::new();
        // Base blanca (o casi negra) y sin sombras de color.
        let (bg, side) = match (dark, self.accent.as_str()) {
            (false, "rosa") => ("#fffafc", "#fdf1f6"),
            (false, _) => ("#ffffff", "#fafafa"),
            (true, "rosa") => ("#1f1a1d", "#262024"),
            (true, _) => ("#1c1c1c", "#222222"),
        };
        css.push_str(&format!(
            ":root {{ --window-bg-color: {bg}; --view-bg-color: {bg}; \
             --headerbar-bg-color: {bg}; --sheet-bg-color: {bg}; \
             --dialog-bg-color: {bg}; --popover-bg-color: {bg}; \
             --sidebar-bg-color: {side}; --headerbar-shade-color: transparent; }}\n"
        ));
        match self.accent.as_str() {
            "sistema" => {}
            "mono" => css.push_str(
                ":root { --accent-bg-color: var(--window-fg-color); \
                 --accent-color: var(--window-fg-color); \
                 --accent-fg-color: var(--window-bg-color); }\n",
            ),
            id => {
                let color = ACCENTS
                    .iter()
                    .find(|a| a.0 == id)
                    .and_then(|a| a.2)
                    .unwrap_or("#e0609a");
                // --accent-color (texto) lo deriva libadwaita del fondo.
                css.push_str(&format!(
                    ":root {{ --accent-bg-color: {color}; --accent-fg-color: #ffffff; }}\n"
                ));
            }
        }
        css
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
    fn css_per_accent() {
        let mut t = Theme::default();
        assert!(t.css(false).contains("#ffffff"));
        assert!(t.css(false).contains("var(--window-fg-color)"));
        t.accent = "rosa".into();
        assert!(t.css(false).contains("#e0609a"));
        assert!(t.css(true).contains("#1f1a1d"));
        t.accent = "sistema".into();
        assert!(!t.css(false).contains("--accent-bg-color"));
    }
}
