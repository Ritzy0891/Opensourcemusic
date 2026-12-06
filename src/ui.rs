//! Ventana principal: lista de canciones + barra de reproducción inferior.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gio, glib};

use crate::library::{self, Track};
use crate::player::{Event, Player};

struct Ui {
    player: Player,
    bus_watch: RefCell<Option<gst::bus::BusWatchGuard>>,
    current: Cell<Option<usize>>,
    playing: Cell<bool>,
    /// Momento (µs monotónicos) del último seek aún sin confirmar.
    seek_pending: Cell<Option<i64>>,
    stack: gtk::Stack,
    empty: adw::StatusPage,
    store: gio::ListStore,
    title: gtk::Label,
    artist: gtk::Label,
    play_button: gtk::Button,
    seek: gtk::Scale,
    position: gtk::Label,
    duration: gtk::Label,
}

pub fn build_window(app: &adw::Application) {
    let store = gio::ListStore::new::<glib::BoxedAnyObject>();
    let selection = gtk::NoSelection::new(Some(store.clone()));
    let list = gtk::ListView::new(Some(selection), Some(row_factory()));
    list.set_single_click_activate(true);
    list.add_css_class("navigation-sidebar");

    let scrolled = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .child(&list)
        .vexpand(true)
        .build();

    let empty = adw::StatusPage::builder()
        .icon_name("folder-music-symbolic")
        .title("No hay canciones")
        .build();
    let loading = gtk::Spinner::builder()
        .spinning(true)
        .halign(gtk::Align::Center)
        .build();

    let stack = gtk::Stack::new();
    stack.add_named(&loading, Some("loading"));
    stack.add_named(&empty, Some("empty"));
    stack.add_named(&scrolled, Some("list"));

    let (bar, ui) = player_bar(store, stack.clone(), empty);

    let toolbar = adw::ToolbarView::new();
    let header = adw::HeaderBar::new();
    header.set_title_widget(Some(&gtk::Label::new(None)));
    let folder_button = gtk::Button::from_icon_name("folder-music-symbolic");
    folder_button.set_tooltip_text(Some("Elegir carpeta de música"));
    header.pack_end(&folder_button);
    toolbar.add_top_bar(&header);
    toolbar.set_content(Some(&stack));
    toolbar.add_bottom_bar(&bar);

    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title("Opensourcemusic")
        .default_width(900)
        .default_height(640)
        .content(&toolbar)
        .build();

    connect_player(&ui);

    let ui_clone = ui.clone();
    list.connect_activate(move |_, pos| play_index(&ui_clone, pos as usize));

    let u = ui.clone();
    let win = window.clone();
    folder_button.connect_clicked(move |_| choose_folder(&u, &win));

    load_library(ui);
    window.present();
}

/// Escanea en un hilo aparte para no bloquear la interfaz.
fn load_library(ui: Rc<Ui>) {
    glib::spawn_future_local(async move {
        let dir = library::music_dir();
        ui.empty
            .set_description(Some(&format!("Añade música a {}", dir.display())));
        ui.stack.set_visible_child_name("loading");
        let tracks = gio::spawn_blocking(move || library::scan(&dir))
            .await
            .unwrap_or_default();

        ui.stack
            .set_visible_child_name(if tracks.is_empty() { "empty" } else { "list" });
        let items: Vec<_> = tracks.into_iter().map(glib::BoxedAnyObject::new).collect();
        ui.store.splice(0, ui.store.n_items(), &items);
    });
}

fn choose_folder(ui: &Rc<Ui>, window: &adw::ApplicationWindow) {
    let dialog = gtk::FileDialog::builder()
        .title("Elegir carpeta de música")
        .initial_folder(&gio::File::for_path(library::music_dir()))
        .build();
    let ui = ui.clone();
    dialog.select_folder(Some(window), gio::Cancellable::NONE, move |res| {
        let Some(dir) = res.ok().and_then(|f| f.path()) else {
            return;
        };
        if let Err(err) = library::set_music_dir(&dir) {
            eprintln!("No se pudo guardar la carpeta: {err}");
        }
        ui.player.stop();
        ui.current.set(None);
        ui.title.set_label("");
        ui.artist.set_label("");
        load_library(ui.clone());
    });
}

fn row_factory() -> gtk::SignalListItemFactory {
    let factory = gtk::SignalListItemFactory::new();
    factory.connect_setup(|_, item| {
        let item = item.downcast_ref::<gtk::ListItem>().unwrap();

        let title = gtk::Label::builder()
            .xalign(0.0)
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .build();
        let artist = gtk::Label::builder()
            .xalign(0.0)
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .build();
        artist.add_css_class("dim-label");
        artist.add_css_class("caption");
        let text = gtk::Box::new(gtk::Orientation::Vertical, 2);
        text.set_hexpand(true);
        text.append(&title);
        text.append(&artist);

        let album = gtk::Label::builder()
            .xalign(0.0)
            .width_chars(24)
            .max_width_chars(24)
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .build();
        album.add_css_class("dim-label");
        let duration = gtk::Label::new(None);
        duration.add_css_class("dim-label");
        duration.add_css_class("numeric");

        let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        row.set_margin_top(6);
        row.set_margin_bottom(6);
        row.set_margin_start(6);
        row.set_margin_end(6);
        row.append(&text);
        row.append(&album);
        row.append(&duration);
        item.set_child(Some(&row));
    });
    factory.connect_bind(|_, item| {
        let item = item.downcast_ref::<gtk::ListItem>().unwrap();
        let obj = item.item().and_downcast::<glib::BoxedAnyObject>().unwrap();
        let track = obj.borrow::<Track>();
        let row = item.child().unwrap();

        let text = row.first_child().unwrap();
        let album = text.next_sibling().unwrap();
        let duration = album.next_sibling().unwrap();
        let title = text.first_child().unwrap();
        let artist = title.next_sibling().unwrap();

        set_label(&title, &track.title);
        set_label(&artist, &track.artist);
        set_label(&album, &track.album);
        set_label(&duration, &library::format_time(track.duration_secs));
    });
    factory
}

fn set_label(widget: &gtk::Widget, text: &str) {
    widget.downcast_ref::<gtk::Label>().unwrap().set_label(text);
}

fn player_bar(
    store: gio::ListStore,
    stack: gtk::Stack,
    empty: adw::StatusPage,
) -> (gtk::Box, Rc<Ui>) {
    let button = |icon: &str, tooltip: &str| {
        let b = gtk::Button::from_icon_name(icon);
        b.set_tooltip_text(Some(tooltip));
        b.add_css_class("flat");
        b.set_valign(gtk::Align::Center);
        b
    };
    let prev = button("media-skip-backward-symbolic", "Anterior");
    let play_button = button("media-playback-start-symbolic", "Reproducir");
    play_button.add_css_class("circular");
    let next = button("media-skip-forward-symbolic", "Siguiente");

    let title = gtk::Label::builder()
        .xalign(0.0)
        .ellipsize(gtk::pango::EllipsizeMode::End)
        .build();
    title.add_css_class("heading");
    let artist = gtk::Label::builder()
        .xalign(0.0)
        .ellipsize(gtk::pango::EllipsizeMode::End)
        .build();
    artist.add_css_class("dim-label");
    artist.add_css_class("caption");
    let info = gtk::Box::new(gtk::Orientation::Vertical, 2);
    info.set_valign(gtk::Align::Center);
    info.set_size_request(200, -1);
    info.append(&title);
    info.append(&artist);

    let position = gtk::Label::new(Some("0:00"));
    let duration = gtk::Label::new(Some("0:00"));
    for l in [&position, &duration] {
        l.add_css_class("dim-label");
        l.add_css_class("numeric");
        l.add_css_class("caption");
    }
    let seek = gtk::Scale::with_range(gtk::Orientation::Horizontal, 0.0, 1.0, 1.0);
    seek.set_hexpand(true);
    seek.set_valign(gtk::Align::Center);

    let bar = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    bar.add_css_class("toolbar");
    for w in [
        prev.upcast_ref::<gtk::Widget>(),
        play_button.upcast_ref(),
        next.upcast_ref(),
        info.upcast_ref(),
        position.upcast_ref(),
        seek.upcast_ref(),
        duration.upcast_ref(),
    ] {
        bar.append(w);
    }

    let ui = Rc::new(Ui {
        player: Player::new(),
        bus_watch: RefCell::default(),
        current: Cell::new(None),
        playing: Cell::new(false),
        seek_pending: Cell::new(None),
        stack,
        empty,
        store,
        title,
        artist,
        play_button: play_button.clone(),
        seek: seek.clone(),
        position,
        duration,
    });

    let u = ui.clone();
    play_button.connect_clicked(move |_| toggle_play(&u));
    let u = ui.clone();
    next.connect_clicked(move |_| step(&u, 1));
    let u = ui.clone();
    prev.connect_clicked(move |_| step(&u, -1));
    let u = ui.clone();
    // `change-value` solo se emite cuando el usuario mueve la barra.
    seek.connect_change_value(move |_, _, value| {
        // Mostramos el nuevo tiempo al instante e ignoramos las posiciones
        // antiguas que GStreamer aún tenga en cola hasta que confirme el seek.
        u.seek_pending.set(Some(glib::monotonic_time()));
        u.position.set_label(&library::format_time(value as u64));
        u.player.seek_secs(value);
        glib::Propagation::Proceed
    });

    (bar, ui)
}

fn connect_player(ui: &Rc<Ui>) {
    // Weak para no crear un ciclo Ui -> guard -> closure -> Ui.
    let weak = Rc::downgrade(ui);
    let guard = ui.player.watch(move |event| {
        let Some(u) = weak.upgrade() else { return };
        match event {
            Event::Position(secs) => {
                // Por si nunca llega SeekDone, no bloqueamos más de 2 s.
                if u.seek_pending
                    .get()
                    .is_some_and(|t| glib::monotonic_time() - t < 2_000_000)
                {
                    return;
                }
                u.seek_pending.set(None);
                u.seek.set_value(secs as f64);
                u.position.set_label(&library::format_time(secs));
            }
            Event::Duration(secs) => {
                u.seek.set_range(0.0, secs.max(1) as f64);
                u.duration.set_label(&library::format_time(secs));
            }
            Event::Playing(playing) => {
                u.playing.set(playing);
                let (icon, tip) = if playing {
                    ("media-playback-pause-symbolic", "Pausar")
                } else {
                    ("media-playback-start-symbolic", "Reproducir")
                };
                u.play_button.set_icon_name(icon);
                u.play_button.set_tooltip_text(Some(tip));
            }
            Event::EndOfStream => step(&u, 1),
            Event::SeekDone => u.seek_pending.set(None),
        }
    });
    ui.bus_watch.replace(Some(guard));
}

fn play_index(ui: &Ui, index: usize) {
    let Some(obj) = ui
        .store
        .item(index as u32)
        .and_downcast::<glib::BoxedAnyObject>()
    else {
        return;
    };
    let track = obj.borrow::<Track>();
    ui.current.set(Some(index));
    ui.title.set_label(&track.title);
    ui.artist.set_label(&track.artist);
    ui.player.load_and_play(&track.path);
}

fn toggle_play(ui: &Ui) {
    match ui.current.get() {
        None => play_index(ui, 0),
        Some(_) if ui.playing.get() => ui.player.pause(),
        Some(_) => ui.player.play(),
    }
}

/// Avanza (`1`) o retrocede (`-1`) en la lista; se detiene en los extremos.
fn step(ui: &Ui, delta: isize) {
    let len = ui.store.n_items() as isize;
    let Some(cur) = ui.current.get() else {
        return play_index(ui, 0);
    };
    let next = cur as isize + delta;
    if (0..len).contains(&next) {
        play_index(ui, next as usize);
    }
}
