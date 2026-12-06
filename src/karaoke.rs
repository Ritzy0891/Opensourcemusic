//! Modo karaoke a pantalla completa: línea anterior (pequeña), actual
//! (enorme) y las dos siguientes, alineadas a la izquierda. El tamaño de letra
//! crece con la ventana. Si el .lrc trae tiempos por palabra, se iluminan al cantarlas.

use adw::prelude::*;
use gtk::{glib, pango};

use crate::lyrics::Line;

pub struct Karaoke {
    window: adw::Window,
    prev: gtk::Label,
    current: gtk::Label,
    next: gtk::Label,
    next2: gtk::Label,
}

impl Karaoke {
    pub fn new(parent: &impl IsA<gtk::Window>) -> Self {
        let label = |class: &str| {
            let l = gtk::Label::builder()
                .wrap(true)
                .xalign(0.0)
                .justify(gtk::Justification::Left)
                .build();
            l.add_css_class(class);
            l
        };
        let prev = label("karaoke-side");
        let current = label("karaoke-current");
        let next = label("karaoke-next");
        let next2 = label("karaoke-next");
        let lines = gtk::Box::new(gtk::Orientation::Vertical, 24);
        lines.set_valign(gtk::Align::Center);
        lines.set_margin_start(96);
        lines.set_margin_end(96);
        lines.append(&prev);
        lines.append(&current);
        lines.append(&next);
        lines.append(&next2);

        let hint = gtk::Label::new(Some("Esc o clic para salir"));
        hint.add_css_class("dim-label");
        hint.add_css_class("caption");
        hint.set_margin_bottom(16);
        let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
        lines.set_vexpand(true);
        content.append(&lines);
        content.append(&hint);

        let window = adw::Window::builder()
            .transient_for(parent)
            .modal(true)
            .hide_on_close(true)
            .content(&content)
            .build();
        window.add_css_class("karaoke");
        let w = window.clone();
        let click = gtk::GestureClick::new();
        click.connect_released(move |_, _, _, _| w.close());
        window.add_controller(click);
        let esc = gtk::ShortcutController::new();
        esc.add_shortcut(gtk::Shortcut::new(
            gtk::ShortcutTrigger::parse_string("Escape"),
            Some(gtk::NamedAction::new("window.close")),
        ));
        window.add_controller(esc);

        Self {
            window,
            prev,
            current,
            next,
            next2,
        }
    }

    pub fn present(&self) {
        self.window.fullscreen();
        self.window.present();
    }

    pub fn is_visible(&self) -> bool {
        self.window.is_visible()
    }

    pub fn update(&self, lines: &[Line], secs: f64) {
        self.fit_text();
        let synced = lines.iter().any(|l| l.time.is_some());
        if !synced {
            self.prev.set_label("");
            self.current.set_label("Sin letra sincronizada");
            self.next.set_label("");
            self.next2.set_label("");
            return;
        }
        let index = lines
            .iter()
            .rposition(|l| l.time.is_some_and(|t| t <= secs + 0.15));
        let text = |i: Option<usize>| i.and_then(|i| lines.get(i)).map_or("", |l| &l.text);
        self.prev
            .set_label(text(index.and_then(|i| i.checked_sub(1))));
        let after = index.map_or(0, |i| i + 1);
        self.next.set_label(text(Some(after)));
        self.next2.set_label(text(Some(after + 1)));
        match index.map(|i| &lines[i]) {
            Some(line) if !line.words.is_empty() => {
                self.current.set_markup(&words_markup(line, secs))
            }
            Some(line) => self.current.set_label(&line.text),
            None => self.current.set_label("…"),
        }
    }
}

impl Karaoke {
    /// Tamaños de letra en proporción al ancho de la ventana.
    fn fit_text(&self) {
        let width = self.window.width().max(640) as f64;
        set_size(&self.current, width / 15.0);
        set_size(&self.next, width / 34.0);
        set_size(&self.next2, width / 34.0);
        set_size(&self.prev, width / 42.0);
    }
}

fn set_size(label: &gtk::Label, px: f64) {
    let attrs = pango::AttrList::new();
    attrs.insert(pango::AttrSize::new_size_absolute(
        (px * pango::SCALE as f64) as i32,
    ));
    label.set_attributes(Some(&attrs));
}

/// Palabras ya cantadas a opacidad completa; las que faltan, atenuadas.
fn words_markup(line: &Line, secs: f64) -> String {
    line.words
        .iter()
        .map(|w| {
            let alpha = if w.time <= secs + 0.1 { "100%" } else { "35%" };
            format!(
                "<span alpha=\"{alpha}\">{}</span>",
                glib::markup_escape_text(&w.text)
            )
        })
        .collect::<Vec<_>>()
        .join(" ")
}
