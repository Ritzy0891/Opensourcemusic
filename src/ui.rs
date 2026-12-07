//! Ventana principal: lista de canciones, barra inferior y la hoja
//! «Reproduciendo ahora» (carátula grande + letra sincronizada).

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gdk, gio, glib, graphene};

use crate::covers;
use crate::groups::{self, Group, Kind};
use crate::karaoke::Karaoke;
use crate::library::{self, Track};
use crate::lyrics::{self, Line};
use crate::mpris;
use crate::online;
use crate::player::{Event, Player};
use crate::playlists::{self, Playlist};
use crate::queue::{Queue, Repeat};
use crate::sort;
use crate::state::{self, State};
use crate::stats;
use crate::theme::{self, Scheme};

/// Tamaño lógico de las miniaturas (lista y barra) y de la carátula grande.
const THUMB: i32 = 40;
/// Miniaturas de las filas de la biblioteca (y tamaño de la caché).
const ROW_THUMB: i32 = 56;
const BIG: i32 = 720;
/// Miniaturas de la cola (reutilizan la caché de la lista).
const QUEUE_THUMB: i32 = 48;

const CSS: &str = "
.cover { border-radius: 6px; }
.big-cover { border-radius: 16px; background-color: alpha(currentColor, 0.06); }
button.big-icon { min-width: 48px; min-height: 48px; }
button.big-icon image { -gtk-icon-size: 26px; }
button.big-play { min-width: 80px; min-height: 80px; }
button.big-play image { -gtk-icon-size: 32px; }
scale.thin trough { min-height: 6px; border-radius: 3px; }
scale.thin slider { min-width: 18px; min-height: 18px; margin: -7px; }
.lyrics, .lyrics > row { background: none; }
.lyrics > row { padding: 8px 12px; border-radius: 10px; }
.lyric { font-size: 1.7em; font-weight: 600; opacity: 0.45; transition: opacity 200ms; }
.lyric.current { opacity: 1; font-size: 2.2em; font-weight: 800; color: var(--accent-color); }
.queue > row { padding: 2px 6px; border-radius: 12px; background: none; }
.queue > row:hover { background-color: alpha(currentColor, 0.06); }
.queue .cover { border-radius: 8px; }
.queue-title { font-weight: 700; font-size: 1.1em; }
.queue .current .queue-title, .queue-playing { color: var(--accent-color); }
.rank { min-width: 2em; }
.row-menu > button { opacity: 0; }
row:hover .row-menu > button, row:focus-within .row-menu > button, .row-menu > button:checked { opacity: 1; }
.row-title { font-size: 1.15em; font-weight: 600; }
.row-cover { border-radius: 8px; }
.karaoke-current { font-weight: 800; line-height: 1.1; }
.karaoke-next { font-weight: 700; opacity: 0.85; }
.karaoke-side { font-weight: 700; opacity: 0.4; }
.swatch { min-width: 28px; min-height: 28px; padding: 0; border-radius: 999px; box-shadow: inset 0 0 0 1px rgba(0,0,0,0.15); }
.swatch:checked { outline: 2px solid var(--window-fg-color); outline-offset: 2px; }
.swatch.mono { background: linear-gradient(135deg, #ffffff 50%, #1c1c1c 50%); }
.swatch.rosa { background: linear-gradient(135deg, #fdeef4 50%, #d6336c 50%); }
.swatch.orquidea { background: linear-gradient(135deg, #fbeff5 50%, #d56199 50%); }
.swatch.morado { background: linear-gradient(135deg, #f3eefc 50%, #7e4bc4 50%); }
.swatch.azul { background: linear-gradient(135deg, #edf4fd 50%, #2f6fd1 50%); }
.swatch.cancion { background: linear-gradient(135deg, #c0392b, #d56199 35%, #7e4bc4 65%, #2f8a46); }
.swatch.cancion-app { background: linear-gradient(135deg, #c0392b, #d56199 35%, #7e4bc4 65%, #2f8a46); box-shadow: inset 0 0 0 4px rgba(255,255,255,0.7); }
.swatch.verde { background: linear-gradient(135deg, #edf7f0 50%, #2f8a46 50%); }
";

/// Cambia entre la biblioteca y «Reproduciendo ahora» (página completa).
#[derive(Clone)]
struct Sheet(gtk::Stack);

impl Sheet {
    fn is_open(&self) -> bool {
        self.0.visible_child_name().as_deref() == Some("now")
    }

    fn set_open(&self, open: bool) {
        // Sin animación: con dibujo por CPU, deslizar toda la ventana se
        // trababa y dejaba ver la biblioteca detrás.
        self.0
            .set_visible_child_name(if open { "now" } else { "library" });
    }
}

/// Controles de reproducción. Hay dos juegos: la barra inferior y la hoja.
struct Controls {
    cover: gtk::Image,
    /// Carátula grande que se adapta al tamaño (solo en la página completa).
    picture: gtk::Picture,
    title: gtk::Label,
    artist: gtk::Label,
    prev: gtk::Button,
    play: gtk::Button,
    next: gtk::Button,
    shuffle: gtk::ToggleButton,
    repeat: gtk::Button,
    seek: gtk::Scale,
    position: gtk::Label,
    duration: gtk::Label,
}

struct Ui {
    player: Player,
    bus_watch: RefCell<Option<gst::bus::BusWatchGuard>>,
    queue: RefCell<Queue<glib::BoxedAnyObject>>,
    /// Si ya se restauró el estado guardado (solo al primer escaneo).
    restored: Cell<bool>,
    /// Posición restaurada pendiente de aplicar a la barra cuando se sepa la duración.
    resume_at: Cell<Option<f64>>,
    mpris: RefCell<Option<Rc<mpris::Player>>>,
    /// Contador para dar a cada reproducción un id de pista MPRIS distinto.
    track_serial: Cell<u64>,
    sheet: Sheet,
    search_entry: gtk::SearchEntry,
    playing: Cell<bool>,
    /// Momento (µs monotónicos) del último seek aún sin confirmar.
    seek_pending: Cell<Option<i64>>,
    window: adw::ApplicationWindow,
    stack: gtk::Stack,
    empty: adw::StatusPage,
    store: gio::ListStore,
    visible: gtk::SortListModel,
    sorter: gtk::CustomSorter,
    playlists: RefCell<Vec<Playlist>>,
    /// Posición de cada canción en la lista .m3u abierta (vacío si no hay).
    playlist_order: RefCell<HashMap<PathBuf, usize>>,
    /// Orden elegido para la lista (ver `sort::MODES`).
    sort_mode: RefCell<String>,
    /// Escuchas por canción, solo cuando se ordena por «Más escuchadas».
    play_counts: RefCell<HashMap<PathBuf, usize>>,
    filter: gtk::CustomFilter,
    search: RefCell<String>,
    tabs: adw::ToggleGroup,
    /// Álbum o artista abierto (filtra la lista de canciones).
    group_filter: RefCell<Option<(Kind, String)>>,
    group_header: gtk::Box,
    group_title: gtk::Label,
    groups_store: gio::ListStore,
    /// Grupos que pasan la búsqueda (lo que muestra la lista).
    groups_visible: gtk::FilterListModel,
    groups_filter: gtk::CustomFilter,
    /// De qué tipo son los grupos construidos (None: hay que rehacerlos).
    groups_kind: Cell<Option<Kind>>,
    top_period: adw::ToggleGroup,
    top_list: gtk::ListBox,
    top_items: RefCell<Vec<glib::BoxedAnyObject>>,
    /// Si la canción actual ya se contó como escuchada.
    counted: Cell<bool>,
    volume: gtk::Scale,
    volume_button: gtk::MenuButton,
    monitors: RefCell<Vec<gio::FileMonitor>>,
    rescan_timer: RefCell<Option<glib::SourceId>>,
    /// Errores seguidos (para no saltar sin fin si nada se puede reproducir).
    errors_in_row: Cell<u32>,
    /// Se crea la primera vez que se abre.
    karaoke: std::cell::OnceCell<Karaoke>,
    bar: Controls,
    full: Controls,
    lyrics_list: gtk::ListBox,
    lyrics_scroll: gtk::ScrolledWindow,
    lyrics: RefCell<Vec<Line>>,
    lyric_index: Cell<Option<usize>>,
    lyric_anim: RefCell<Option<adw::TimedAnimation>>,
    queue_list: gtk::ListView,
    queue_store: gio::ListStore,
    thumbs: RefCell<HashMap<PathBuf, Option<gdk::Texture>>>,
    thumbs_loading: RefCell<HashSet<PathBuf>>,
    thumb_waiters: RefCell<HashMap<PathBuf, Vec<glib::WeakRef<gtk::Image>>>>,
}

pub fn build_window(app: &adw::Application) {
    load_css();

    let store = gio::ListStore::new::<glib::BoxedAnyObject>();
    let filter = gtk::CustomFilter::new(|_| true);
    let filtered = gtk::FilterListModel::new(Some(store.clone()), Some(filter.clone()));
    // Solo ordena cuando hay una lista .m3u abierta (en su orden).
    let sorter = gtk::CustomSorter::new(|_, _| gtk::Ordering::Equal);
    let visible = gtk::SortListModel::new(Some(filtered), Some(sorter.clone()));
    let selection = gtk::NoSelection::new(Some(visible.clone()));
    let list = gtk::ListView::new(Some(selection), None::<gtk::ListItemFactory>);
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
    // Cabecera de un álbum o artista abierto: «← Nombre».
    let back = icon_button("go-previous-symbolic", "Volver");
    let group_title = ellipsized();
    group_title.add_css_class("heading");
    let group_header = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    group_header.set_margin_start(6);
    group_header.set_margin_top(4);
    group_header.append(&back);
    group_header.append(&group_title);
    group_header.set_visible(false);
    let songs_page = gtk::Box::new(gtk::Orientation::Vertical, 0);
    songs_page.append(&group_header);
    songs_page.append(&scrolled);

    let groups_store = gio::ListStore::new::<glib::BoxedAnyObject>();
    let groups_filter = gtk::CustomFilter::new(|_| true);
    let groups_visible =
        gtk::FilterListModel::new(Some(groups_store.clone()), Some(groups_filter.clone()));
    let groups_list = gtk::ListView::new(
        Some(gtk::NoSelection::new(Some(groups_visible.clone()))),
        None::<gtk::ListItemFactory>,
    );
    groups_list.set_single_click_activate(true);
    groups_list.add_css_class("navigation-sidebar");
    let groups_scrolled = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .child(&groups_list)
        .vexpand(true)
        .build();

    let stack = gtk::Stack::new();
    stack.add_named(&loading, Some("loading"));
    stack.add_named(&empty, Some("empty"));
    stack.add_named(&songs_page, Some("list"));
    stack.add_named(&groups_scrolled, Some("groups"));

    // Pestaña Top: periodo + ranking.
    let top_period = adw::ToggleGroup::new();
    top_period.add_css_class("flat");
    top_period.set_halign(gtk::Align::Center);
    for (name, label) in [("week", "Semana"), ("month", "Mes"), ("all", "Siempre")] {
        top_period.add(adw::Toggle::builder().name(name).label(label).build());
    }
    top_period.set_active_name(Some("week"));
    let top_list = gtk::ListBox::new();
    top_list.add_css_class("navigation-sidebar");
    top_list.set_selection_mode(gtk::SelectionMode::None);
    top_list.set_placeholder(Some(&dim_label("Aún no hay escuchas en este periodo")));
    let top_page = gtk::Box::new(gtk::Orientation::Vertical, 6);
    top_page.set_margin_top(6);
    top_page.append(&top_period);
    top_page.append(
        &gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .child(&top_list)
            .vexpand(true)
            .build(),
    );
    stack.add_named(&top_page, Some("top"));

    let tabs = adw::ToggleGroup::new();
    tabs.add_css_class("flat");
    // Álbumes, Listas y Top siguen en el código, pero fuera de la barra.
    for (name, label) in [("songs", "Canciones"), ("artists", "Artistas")] {
        tabs.add(adw::Toggle::builder().name(name).label(label).build());
    }
    tabs.set_active_name(Some("songs"));

    let folder_button = gtk::Button::from_icon_name("folder-music-symbolic");
    folder_button.set_tooltip_text(Some("Elegir carpeta de música"));
    let header = adw::HeaderBar::new();
    // Pestañas a la izquierda, búsqueda siempre visible a la derecha.
    header.pack_start(&tabs);
    header.set_title_widget(Some(&gtk::Box::new(gtk::Orientation::Horizontal, 0)));
    header.pack_end(&settings_menu());
    header.pack_end(&folder_button);
    let search_entry = gtk::SearchEntry::builder()
        .placeholder_text("Buscar canción o artista")
        .width_request(280)
        .valign(gtk::Align::Center)
        .build();
    let sort_button = sort_menu();
    header.pack_end(&sort_button);
    header.pack_end(&search_entry);
    let toolbar = adw::ToolbarView::new();
    toolbar.add_top_bar(&header);
    toolbar.set_content(Some(&stack));

    let (bar, bar_widget) = Controls::compact();
    let (full, full_widget) = Controls::full();

    let lyrics_list = gtk::ListBox::new();
    lyrics_list.add_css_class("lyrics");
    lyrics_list.set_selection_mode(gtk::SelectionMode::None);
    lyrics_list.set_activate_on_single_click(true);
    lyrics_list.set_placeholder(Some(&dim_label("Sin letra")));
    lyrics_list.set_valign(gtk::Align::Center);
    let lyrics_scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vscrollbar_policy(gtk::PolicyType::External)
        .child(&lyrics_list)
        .hexpand(true)
        .vexpand(true)
        .build();

    // Cola: lista virtual con miniatura, título y artista (como la biblioteca).
    let queue_store = gio::ListStore::new::<glib::BoxedAnyObject>();
    let queue_list = gtk::ListView::new(
        Some(gtk::NoSelection::new(Some(queue_store.clone()))),
        None::<gtk::ListItemFactory>,
    );
    queue_list.set_single_click_activate(true);
    queue_list.add_css_class("navigation-sidebar");
    queue_list.add_css_class("queue");
    let queue_scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vscrollbar_policy(gtk::PolicyType::External)
        .child(&queue_list)
        .vexpand(true)
        .build();

    // Panel derecho: Letra / Cola.
    let panel_stack = gtk::Stack::new();
    panel_stack.set_transition_type(gtk::StackTransitionType::Crossfade);
    let lyrics_page = gtk::Box::new(gtk::Orientation::Vertical, 8);
    lyrics_page.append(&lyrics_scroll);
    panel_stack.add_named(&lyrics_page, Some("lyrics"));
    panel_stack.add_named(&queue_scroll, Some("queue"));
    let panel_tabs = adw::ToggleGroup::new();
    panel_tabs.add_css_class("round");
    panel_tabs.set_halign(gtk::Align::Center);
    for (name, label) in [("lyrics", "Letra"), ("queue", "Cola")] {
        panel_tabs.add(adw::Toggle::builder().name(name).label(label).build());
    }
    panel_tabs.set_active_name(Some("lyrics"));
    let shown_panel = panel_stack.clone();
    panel_tabs.connect_active_name_notify(move |t| {
        if let Some(name) = t.active_name() {
            shown_panel.set_visible_child_name(&name);
        }
    });
    let panel = gtk::Box::new(gtk::Orientation::Vertical, 12);
    panel.set_hexpand(true);
    panel.append(&panel_stack);

    // «Reproduciendo ahora»: página completa (carátula y controles a la
    // izquierda, letra o cola a la derecha), como en el diseño.
    full_widget.set_margin_start(48);
    full_widget.set_margin_end(48);
    panel.set_margin_start(32);
    panel.set_margin_end(32);
    panel.set_margin_top(12);
    panel.set_margin_bottom(12);
    let sheet_content = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    // Mitad y mitad: carátula y controles / letra.
    sheet_content.set_homogeneous(true);
    sheet_content.append(&full_widget);
    sheet_content.append(&panel);
    let close_button = icon_button("go-down-symbolic", "Volver a la biblioteca (Esc)");
    let now_header = adw::HeaderBar::new();
    now_header.pack_start(&close_button);
    now_header.set_title_widget(Some(&panel_tabs));
    let now_page = adw::ToolbarView::new();
    // Fondo opaco del tema.
    now_page.add_css_class("background");
    now_page.add_css_class("now-page");
    now_page.add_top_bar(&now_header);
    now_page.set_content(Some(&sheet_content));

    // Volumen: botón con un deslizador en la barra inferior.
    let volume = gtk::Scale::with_range(gtk::Orientation::Horizontal, 0.0, 1.0, 0.05);
    volume.set_width_request(160);
    volume.set_value(1.0);
    let volume_button = gtk::MenuButton::builder()
        .icon_name("audio-volume-high-symbolic")
        .tooltip_text("Volumen")
        .valign(gtk::Align::Center)
        .css_classes(["flat"])
        .popover(&gtk::Popover::builder().child(&volume).build())
        .build();
    bar_widget
        .downcast_ref::<gtk::Box>()
        .unwrap()
        .append(&volume_button);

    toolbar.add_bottom_bar(&bar_widget);
    let pages = gtk::Stack::builder()
        .transition_type(gtk::StackTransitionType::None)
        .build();
    pages.add_named(&toolbar, Some("library"));
    pages.add_named(&now_page, Some("now"));
    let sheet = Sheet(pages.clone());
    let open_gesture = gtk::GestureClick::new();
    let s = sheet.clone();
    open_gesture.connect_released(move |_, _, _, _| s.set_open(true));
    bar_widget.add_controller(open_gesture);
    let s = sheet.clone();
    close_button.connect_clicked(move |_| s.set_open(false));

    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title("Opensourcemusic")
        .default_width(900)
        .default_height(640)
        .content(&pages)
        .build();

    let ui = Rc::new(Ui {
        player: Player::new(),
        bus_watch: RefCell::default(),
        queue: RefCell::default(),
        restored: Cell::new(false),
        resume_at: Cell::new(None),
        mpris: RefCell::default(),
        track_serial: Cell::new(0),
        sheet: sheet.clone(),
        search_entry: search_entry.clone(),
        playing: Cell::new(false),
        seek_pending: Cell::new(None),
        window: window.clone(),
        stack,
        empty,
        store,
        visible,
        sorter: sorter.clone(),
        playlists: RefCell::default(),
        playlist_order: RefCell::default(),
        sort_mode: RefCell::new(sort::load()),
        play_counts: RefCell::default(),
        filter: filter.clone(),
        search: RefCell::default(),
        tabs: tabs.clone(),
        group_filter: RefCell::default(),
        group_header,
        group_title,
        groups_store,
        groups_visible,
        groups_filter: groups_filter.clone(),
        groups_kind: Cell::new(None),
        top_period: top_period.clone(),
        top_list: top_list.clone(),
        top_items: RefCell::default(),
        counted: Cell::new(false),
        volume: volume.clone(),
        volume_button: volume_button.clone(),
        monitors: RefCell::default(),
        rescan_timer: RefCell::default(),
        errors_in_row: Cell::new(0),
        karaoke: Default::default(),
        bar,
        full,
        lyrics_list,
        lyrics_scroll,
        lyrics: RefCell::default(),
        lyric_index: Cell::new(None),
        lyric_anim: RefCell::new(None),
        queue_list,
        queue_store,
        thumbs: RefCell::default(),
        thumbs_loading: RefCell::default(),
        thumb_waiters: RefCell::default(),
    });

    list.set_factory(Some(&row_factory(&ui)));
    let u = ui.clone();
    list.connect_activate(move |_, pos| start_from_visible(&u, pos as usize));
    let u = ui.clone();
    let f = filter.clone();
    search_entry.connect_search_changed(move |e| {
        u.search.replace(e.text().to_lowercase());
        // La búsqueda filtra la vista que esté a la vista.
        f.changed(gtk::FilterChange::Different);
        u.groups_filter.changed(gtk::FilterChange::Different);
        u.top_list.invalidate_filter();
    });
    // Al abrir la hoja o cambiar de tamaño, vuelve a centrar la línea actual.
    let u = Rc::downgrade(&ui);
    ui.lyrics_scroll.vadjustment().connect_changed(move |_| {
        if let Some(u) = u.upgrade() {
            scroll_to_lyric(&u, false);
        }
    });
    let u = Rc::downgrade(&ui);
    groups_filter.set_filter_func(move |obj| {
        let Some(u) = u.upgrade() else { return true };
        let query = u.search.borrow();
        let group = obj
            .downcast_ref::<glib::BoxedAnyObject>()
            .unwrap()
            .borrow::<Group>();
        query.is_empty()
            || group.name.to_lowercase().contains(query.as_str())
            || group.detail.to_lowercase().contains(query.as_str())
    });
    let u = Rc::downgrade(&ui);
    top_list.set_filter_func(move |row| {
        let Some(u) = u.upgrade() else { return true };
        let query = u.search.borrow();
        if query.is_empty() {
            return true;
        }
        let items = u.top_items.borrow();
        items.get(row.index() as usize).is_none_or(|o| {
            let t = o.borrow::<Track>();
            [&t.title, &t.artist, &t.album]
                .iter()
                .any(|f| f.to_lowercase().contains(query.as_str()))
        })
    });
    groups_list.set_factory(Some(&group_factory(&ui)));
    let u = ui.clone();
    top_period.connect_active_name_notify(move |_| refresh_top(&u));
    let u = ui.clone();
    top_list.connect_row_activated(move |_, row| {
        let items = u.top_items.borrow().clone();
        start_list(&u, items, row.index() as usize, None);
    });
    let u = ui.clone();
    groups_list.connect_activate(move |_, pos| open_group(&u, pos));
    let u = ui.clone();
    back.connect_clicked(move |_| close_group(&u));
    let u = ui.clone();
    tabs.connect_active_name_notify(move |_| {
        // Cambiar de pestaña cierra el álbum/artista abierto.
        if u.group_filter.borrow().is_some() {
            close_group(&u);
        } else {
            show_view(&u);
        }
    });
    let u = Rc::downgrade(&ui);
    filter.set_filter_func(move |obj| {
        let Some(u) = u.upgrade() else { return true };
        let track = obj
            .downcast_ref::<glib::BoxedAnyObject>()
            .unwrap()
            .borrow::<Track>();
        match u.group_filter.borrow().as_ref() {
            Some((Kind::Playlist, _)) if !u.playlist_order.borrow().contains_key(&track.path) => {
                return false;
            }
            Some((kind, key)) if *kind != Kind::Playlist && groups::key(*kind, &track) != *key => {
                return false;
            }
            _ => {}
        }
        let query = u.search.borrow();
        query.is_empty()
            || [&track.title, &track.artist, &track.album]
                .iter()
                .any(|f| f.to_lowercase().contains(query.as_str()))
    });
    let u = Rc::downgrade(&ui);
    sorter.set_sort_func(move |a, b| {
        let Some(u) = u.upgrade() else {
            return gtk::Ordering::Equal;
        };
        let order = u.playlist_order.borrow();
        let track = |o: &glib::Object| {
            o.downcast_ref::<glib::BoxedAnyObject>()
                .unwrap()
                .borrow::<Track>()
                .clone()
        };
        if order.is_empty() {
            let mode = u.sort_mode.borrow();
            // El escaneo ya viene por artista: no hace falta reordenar.
            if mode.as_str() == sort::MODES[0].0 {
                return gtk::Ordering::Equal;
            }
            let plays = u.play_counts.borrow();
            return sort::compare(&mode, &track(a), &track(b), &plays).into();
        }
        let pos = |o: &glib::Object| {
            let track = o
                .downcast_ref::<glib::BoxedAnyObject>()
                .unwrap()
                .borrow::<Track>();
            order.get(&track.path).copied().unwrap_or(usize::MAX)
        };
        pos(a).cmp(&pos(b)).into()
    });
    if ui.sort_mode.borrow().as_str() == "escuchadas" {
        ui.play_counts.replace(stats::counts());
    }
    // Opciones del botón de ordenar.
    let mut child = sort_button
        .popover()
        .and_then(|p| p.child())
        .and_then(|b| b.first_child());
    while let Some(w) = child {
        if let Some(check) = w.downcast_ref::<gtk::CheckButton>() {
            let u = Rc::downgrade(&ui);
            check.connect_toggled(move |c| {
                if let (true, Some(u)) = (c.is_active(), u.upgrade()) {
                    set_sort(&u, c.widget_name().as_str());
                }
            });
        }
        child = w.next_sibling();
    }
    search_entry.set_key_capture_widget(Some(&window));
    let u = ui.clone();
    ui.queue_list.connect_activate(move |_, pos| {
        u.queue.borrow_mut().jump(pos as usize);
        play_current(&u);
    });
    ui.queue_list.set_factory(Some(&queue_factory(&ui)));
    let u = Rc::downgrade(&ui);
    panel_tabs.connect_active_name_notify(move |t| {
        if let (Some(u), Some("queue")) = (u.upgrade(), t.active_name().as_deref()) {
            scroll_queue(&u);
        }
    });
    let u = ui.clone();
    folder_button.connect_clicked(move |_| choose_folder(&u));
    let u = ui.clone();
    ui.lyrics_list.connect_row_activated(move |_, row| {
        let time = u
            .lyrics
            .borrow()
            .get(row.index() as usize)
            .and_then(|l| l.time);
        if let Some(t) = time {
            seek_to(&u, t);
        }
    });
    for c in [&ui.bar, &ui.full] {
        let u = ui.clone();
        c.play.connect_clicked(move |_| toggle_play(&u));
        let u = ui.clone();
        c.next.connect_clicked(move |_| next(&u, false));
        let u = ui.clone();
        c.prev.connect_clicked(move |_| prev(&u));
        let u = ui.clone();
        c.shuffle
            .connect_toggled(move |b| set_shuffle(&u, b.is_active()));
        let u = ui.clone();
        c.repeat.connect_clicked(move |_| {
            let mode = u.queue.borrow().repeat.cycle();
            set_repeat(&u, mode);
        });
        let u = ui.clone();
        // `change-value` solo se emite cuando el usuario mueve la barra.
        c.seek.connect_change_value(move |_, _, value| {
            seek_to(&u, value);
            glib::Propagation::Proceed
        });
    }

    let u = ui.clone();
    window.connect_close_request(move |_| {
        save_state(&u);
        glib::Propagation::Proceed
    });
    let u = ui.clone();
    volume.connect_value_changed(move |s| set_volume(&u, s.value()));
    connect_player(&ui);
    add_shortcuts(&ui);
    start_mpris(&ui);
    load_library(ui);
    window.present();
}

fn load_css() {
    theme::init();
    let provider = gtk::CssProvider::new();
    provider.load_from_string(CSS);
    gtk::style_context_add_provider_for_display(
        &gdk::Display::default().expect("Sin pantalla"),
        &provider,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
}

impl Controls {
    fn new(cover_size: i32) -> Self {
        let cover = gtk::Image::builder()
            .pixel_size(cover_size)
            .overflow(gtk::Overflow::Hidden)
            .build();
        let title = ellipsized();
        let artist = ellipsized();
        artist.add_css_class("dim-label");
        let position = dim_label("0:00");
        let duration = dim_label("0:00");
        for l in [&position, &duration] {
            l.add_css_class("numeric");
            l.add_css_class("caption");
        }
        let seek = gtk::Scale::with_range(gtk::Orientation::Horizontal, 0.0, 1.0, 1.0);
        seek.set_hexpand(true);
        seek.set_valign(gtk::Align::Center);
        let c = Self {
            cover,
            title,
            artist,
            prev: icon_button("media-skip-backward-symbolic", "Anterior"),
            play: icon_button("media-playback-start-symbolic", "Reproducir"),
            next: icon_button("media-skip-forward-symbolic", "Siguiente"),
            shuffle: gtk::ToggleButton::builder()
                .icon_name("media-playlist-shuffle-symbolic")
                .tooltip_text("Aleatorio")
                .valign(gtk::Align::Center)
                .css_classes(["flat"])
                .build(),
            repeat: icon_button("media-playlist-consecutive-symbolic", "Repetir: no"),
            seek,
            position,
            duration,
            picture: gtk::Picture::builder()
                .can_shrink(true)
                .content_fit(gtk::ContentFit::Cover)
                .overflow(gtk::Overflow::Hidden)
                .build(),
        };
        // Botón relleno con el color del tema; sin «flat», que lo dejaba
        // transparente y con el icono del mismo color que el fondo.
        c.play.remove_css_class("flat");
        c.play.add_css_class("circular");
        c.play.add_css_class("suggested-action");
        c.play.add_css_class("play");
        set_cover(&c.cover, None);
        c
    }

    fn show_cover(&self, texture: Option<&gdk::Texture>) {
        set_cover(&self.cover, texture);
        self.picture.set_paintable(texture);
    }

    /// Barra inferior: al pulsarla se abre la hoja.
    fn compact() -> (Self, gtk::Widget) {
        let c = Self::new(THUMB);
        c.cover.add_css_class("cover");
        c.title.add_css_class("heading");
        c.artist.add_css_class("caption");
        let info = gtk::Box::new(gtk::Orientation::Vertical, 2);
        info.set_valign(gtk::Align::Center);
        info.set_size_request(200, -1);
        info.append(&c.title);
        info.append(&c.artist);

        let bar = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        bar.add_css_class("toolbar");
        bar.add_css_class("bottom-bar");
        append_all(
            &bar,
            &[
                c.cover.upcast_ref(),
                info.upcast_ref(),
                c.prev.upcast_ref(),
                c.play.upcast_ref(),
                c.next.upcast_ref(),
                c.position.upcast_ref(),
                c.seek.upcast_ref(),
                c.duration.upcast_ref(),
                c.shuffle.upcast_ref(),
                c.repeat.upcast_ref(),
            ],
        );
        (c, bar.upcast())
    }

    /// Columna izquierda de «Reproduciendo ahora»: la carátula crece con la
    /// ventana (cuadrada, lo más grande que quepa) y debajo van los controles.
    fn full() -> (Self, gtk::Widget) {
        let c = Self::new(BIG);
        c.picture.add_css_class("big-cover");
        c.title.add_css_class("title-1");
        c.artist.add_css_class("title-4");
        c.artist.set_margin_top(4);
        let times = gtk::CenterBox::new();
        times.set_start_widget(Some(&c.position));
        times.set_end_widget(Some(&c.duration));
        c.seek.add_css_class("thin");
        c.seek.set_margin_top(16);
        let middle = gtk::Box::new(gtk::Orientation::Horizontal, 32);
        append_all(
            &middle,
            &[
                c.prev.upcast_ref(),
                c.play.upcast_ref(),
                c.next.upcast_ref(),
            ],
        );
        c.play.add_css_class("big-play");
        let buttons = gtk::CenterBox::new();
        buttons.set_margin_top(12);
        buttons.set_start_widget(Some(&c.shuffle));
        buttons.set_center_widget(Some(&middle));
        buttons.set_end_widget(Some(&c.repeat));
        for b in [&c.prev, &c.next, &c.repeat] {
            b.add_css_class("big-icon");
        }
        c.shuffle.add_css_class("big-icon");

        let below = gtk::Box::new(gtk::Orientation::Vertical, 0);
        append_all(
            &below,
            &[
                c.title.upcast_ref(),
                c.artist.upcast_ref(),
                c.seek.upcast_ref(),
                times.upcast_ref(),
                buttons.upcast_ref(),
            ],
        );
        let column = crate::cover_column::CoverColumn::new(&c.picture, &below);
        column.set_margin_top(24);
        column.set_margin_bottom(32);
        (c, column.upcast())
    }
}

/// Miniatura de una fila de la biblioteca.
fn row_cover() -> gtk::Image {
    let cover = gtk::Image::builder()
        .pixel_size(ROW_THUMB)
        .overflow(gtk::Overflow::Hidden)
        .build();
    cover.add_css_class("cover");
    cover.add_css_class("row-cover");
    cover
}

/// Caja de una fila de la biblioteca (canciones, álbumes, artistas, top).
fn song_row_box() -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 18);
    row.set_margin_top(6);
    row.set_margin_bottom(6);
    row.set_margin_start(12);
    row.set_margin_end(24);
    row
}

fn icon_button(icon: &str, tooltip: &str) -> gtk::Button {
    let b = gtk::Button::from_icon_name(icon);
    b.set_tooltip_text(Some(tooltip));
    b.add_css_class("flat");
    b.set_valign(gtk::Align::Center);
    b
}

fn ellipsized() -> gtk::Label {
    gtk::Label::builder()
        .xalign(0.0)
        .ellipsize(gtk::pango::EllipsizeMode::End)
        .build()
}

fn dim_label(text: &str) -> gtk::Label {
    let l = gtk::Label::new(Some(text));
    l.add_css_class("dim-label");
    l
}

fn append_all(container: &gtk::Box, children: &[&gtk::Widget]) {
    for c in children {
        container.append(*c);
    }
}

fn set_cover(image: &gtk::Image, texture: Option<&gdk::Texture>) {
    match texture {
        Some(t) => {
            image.remove_css_class("dim-label");
            image.set_paintable(Some(t));
        }
        None => {
            image.add_css_class("dim-label");
            image.set_icon_name(Some("audio-x-generic-symbolic"));
        }
    }
}

/// Escanea en un hilo aparte para no bloquear la interfaz.
fn load_library(ui: Rc<Ui>) {
    glib::spawn_future_local(async move {
        let dir = library::music_dir();
        ui.empty
            .set_description(Some(&format!("Añade música a {}", dir.display())));
        ui.stack.set_visible_child_name("loading");
        let (tracks, lists) =
            gio::spawn_blocking(move || (library::scan(&dir), playlists::find(&dir)))
                .await
                .unwrap_or_default();
        ui.playlists.replace(lists);

        let items: Vec<_> = tracks.into_iter().map(glib::BoxedAnyObject::new).collect();
        ui.store.splice(0, ui.store.n_items(), &items);
        ui.groups_kind.set(None);
        show_view(&ui);
        watch_folder(&ui);
        if !ui.restored.replace(true) {
            restore_state(&ui);
        }
    });
}

/// Retoma la última canción en pausa, con su posición, aleatorio y repetir.
fn restore_state(ui: &Rc<Ui>) {
    let saved = state::load();
    set_volume(ui, saved.volume);
    set_repeat(ui, saved.repeat);
    set_shuffle(ui, saved.shuffle);
    let Some(path) = saved.track else { return };
    let index = (0..ui.visible.n_items()).find(|&i| {
        ui.visible
            .item(i)
            .and_downcast::<glib::BoxedAnyObject>()
            .is_some_and(|o| o.borrow::<Track>().path == path)
    });
    if let Some(index) = index {
        start_queue(ui, index as usize, Some(saved.position));
    }
}

fn save_state(ui: &Ui) {
    let queue = ui.queue.borrow();
    state::save(&State {
        track: current_path(ui),
        position: ui.resume_at.get().unwrap_or_else(|| ui.bar.seek.value()),
        shuffle: queue.shuffle(),
        repeat: queue.repeat,
        volume: ui.volume.value(),
    });
}

fn choose_folder(ui: &Rc<Ui>) {
    let dialog = gtk::FileDialog::builder()
        .title("Elegir carpeta de música")
        .initial_folder(&gio::File::for_path(library::music_dir()))
        .build();
    let ui = ui.clone();
    let window = ui.window.clone();
    dialog.select_folder(Some(&window), gio::Cancellable::NONE, move |res| {
        let Some(dir) = res.ok().and_then(|f| f.path()) else {
            return;
        };
        if let Err(err) = library::set_music_dir(&dir) {
            eprintln!("No se pudo guardar la carpeta: {err}");
        }
        ui.player.stop();
        ui.queue.borrow_mut().clear();
        refresh_queue(&ui);
        for c in [&ui.bar, &ui.full] {
            c.title.set_label("");
            c.artist.set_label("");
            c.show_cover(None);
        }
        show_lyrics(&ui, Vec::new());
        ui.thumbs.borrow_mut().clear();
        load_library(ui.clone());
    });
}

fn row_factory(ui: &Rc<Ui>) -> gtk::SignalListItemFactory {
    let factory = gtk::SignalListItemFactory::new();
    let weak = Rc::downgrade(ui);
    factory.connect_setup(move |_, item| {
        let item = item.downcast_ref::<gtk::ListItem>().unwrap();

        let cover = row_cover();
        let title = ellipsized();
        title.add_css_class("row-title");
        let artist = ellipsized();
        artist.add_css_class("dim-label");
        let text = gtk::Box::new(gtk::Orientation::Vertical, 2);
        text.set_hexpand(true);
        text.set_valign(gtk::Align::Center);
        text.append(&title);
        text.append(&artist);

        let duration = dim_label("");
        duration.add_css_class("numeric");

        let row = song_row_box();
        let menu = song_menu(&weak, &row);
        append_all(
            &row,
            &[
                cover.upcast_ref(),
                text.upcast_ref(),
                duration.upcast_ref(),
                menu.upcast_ref(),
            ],
        );
        // Clic derecho: el mismo menú.
        let right = gtk::GestureClick::builder().button(3).build();
        let m = menu.clone();
        right.connect_pressed(move |g, _, _, _| {
            g.set_state(gtk::EventSequenceState::Claimed);
            m.popup();
        });
        row.add_controller(right);
        item.set_child(Some(&row));
    });

    let ui = Rc::downgrade(ui);
    factory.connect_bind(move |_, item| {
        let Some(ui) = ui.upgrade() else { return };
        let item = item.downcast_ref::<gtk::ListItem>().unwrap();
        let obj = item.item().and_downcast::<glib::BoxedAnyObject>().unwrap();
        let track = obj.borrow::<Track>();
        let row = item.child().unwrap();

        let cover = row.first_child().unwrap();
        let text = cover.next_sibling().unwrap();
        let duration = text.next_sibling().unwrap();
        let title = text.first_child().unwrap();
        let artist = title.next_sibling().unwrap();

        set_label(&title, &track.title);
        set_label(&artist, &track.artist);
        set_label(&duration, &library::format_time(track.duration_secs));
        row.set_widget_name(&track.path.to_string_lossy());

        show_thumb(&ui, cover.downcast_ref().unwrap(), track.path.clone());
    });
    factory
}

/// Botón ⋮ de una fila (se ve al pasar el ratón): reproducir siguiente o
/// añadir a la cola. La fila guarda la ruta de su canción en su nombre.
fn song_menu(ui: &std::rc::Weak<Ui>, row: &gtk::Box) -> gtk::MenuButton {
    let popover = gtk::Popover::new();
    popover.add_css_class("menu");
    let list = gtk::Box::new(gtk::Orientation::Vertical, 0);
    for (label, next) in [("Reproducir siguiente", true), ("Añadir a la cola", false)] {
        let b = gtk::Button::builder()
            .child(&gtk::Label::builder().label(label).xalign(0.0).build())
            .css_classes(["flat"])
            .build();
        let (ui, row, pop) = (ui.clone(), row.downgrade(), popover.clone());
        b.connect_clicked(move |_| {
            pop.popdown();
            if let (Some(ui), Some(row)) = (ui.upgrade(), row.upgrade()) {
                queue_song(&ui, &PathBuf::from(row.widget_name().as_str()), next);
            }
        });
        list.append(&b);
    }
    popover.set_child(Some(&list));
    gtk::MenuButton::builder()
        .icon_name("view-more-symbolic")
        .tooltip_text("Más opciones")
        .valign(gtk::Align::Center)
        .css_classes(["flat", "circular", "row-menu"])
        .popover(&popover)
        .build()
}

/// «Reproducir siguiente» (`next`) o «Añadir a la cola».
fn queue_song(ui: &Rc<Ui>, path: &std::path::Path, next: bool) {
    let found = (0..ui.store.n_items())
        .filter_map(|i| ui.store.item(i).and_downcast::<glib::BoxedAnyObject>())
        .find(|o| o.borrow::<Track>().path == path);
    let Some(obj) = found else { return };
    let was_empty = ui.queue.borrow().current().is_none();
    if next {
        ui.queue.borrow_mut().play_next(obj);
    } else {
        ui.queue.borrow_mut().enqueue(obj);
    }
    if was_empty {
        play_current(ui);
    }
    refresh_queue(ui);
}

/// Botón discreto para elegir el orden de la lista.
fn sort_menu() -> gtk::MenuButton {
    let list = gtk::Box::new(gtk::Orientation::Vertical, 2);
    let title = gtk::Label::builder()
        .label("Ordenar por")
        .xalign(0.0)
        .build();
    title.add_css_class("heading");
    title.set_margin_start(6);
    title.set_margin_bottom(4);
    list.append(&title);
    let current = sort::load();
    let mut first: Option<gtk::CheckButton> = None;
    for &(id, label) in sort::MODES {
        let b = gtk::CheckButton::with_label(label);
        b.set_widget_name(id);
        if let Some(f) = &first {
            b.set_group(Some(f));
        } else {
            first = Some(b.clone());
        }
        b.set_active(current == id);
        list.append(&b);
    }
    list.set_margin_top(6);
    list.set_margin_bottom(6);
    list.set_margin_start(6);
    list.set_margin_end(6);
    gtk::MenuButton::builder()
        .icon_name("view-sort-descending-symbolic")
        .tooltip_text("Ordenar")
        .valign(gtk::Align::Center)
        .popover(&gtk::Popover::builder().child(&list).build())
        .build()
}

/// Cambia el orden de la lista y lo guarda.
fn set_sort(ui: &Ui, mode: &str) {
    if ui.sort_mode.borrow().as_str() == mode {
        return;
    }
    sort::save(mode);
    if mode == "escuchadas" {
        ui.play_counts.replace(stats::counts());
    } else {
        ui.play_counts.borrow_mut().clear();
    }
    ui.sort_mode.replace(mode.to_owned());
    ui.sorter.changed(gtk::SorterChange::Different);
}

fn set_label(widget: &gtk::Widget, text: &str) {
    widget.downcast_ref::<gtk::Label>().unwrap().set_label(text);
}

/// Carga la miniatura en segundo plano y vuelve a pintar la fila al acabar.
/// Pone la miniatura de `path` en `image` (fila de la lista). Si aún no
/// está cargada, la pide y la pondrá al llegar si la fila sigue mostrando
/// esa canción (las filas se reciclan al desplazarse).
fn show_thumb(ui: &Rc<Ui>, image: &gtk::Image, path: PathBuf) {
    image.set_widget_name(&path.to_string_lossy());
    let cached = ui.thumbs.borrow().get(&path).cloned();
    match cached {
        Some(texture) => set_cover(image, texture.as_ref()),
        None => {
            set_cover(image, None);
            ui.thumb_waiters
                .borrow_mut()
                .entry(path.clone())
                .or_default()
                .push(image.downgrade());
            request_thumb(ui, path);
        }
    }
}

/// Carga la miniatura en segundo plano.
fn request_thumb(ui: &Rc<Ui>, path: PathBuf) {
    if !ui.thumbs_loading.borrow_mut().insert(path.clone()) {
        return;
    }
    let size = ROW_THUMB * ui.window.scale_factor();
    let ui = ui.clone();
    glib::spawn_future_local(async move {
        let p = path.clone();
        let texture = gio::spawn_blocking(move || covers::load_thumb(&p, size))
            .await
            .ok()
            .flatten();
        let idle = {
            let mut loading = ui.thumbs_loading.borrow_mut();
            loading.remove(&path);
            loading.is_empty()
        };
        if idle {
            library::release_free_memory();
        }
        let name = path.to_string_lossy();
        let waiters = ui
            .thumb_waiters
            .borrow_mut()
            .remove(&path)
            .unwrap_or_default();
        for image in waiters.iter().filter_map(|w| w.upgrade()) {
            if image.widget_name().as_str() == name {
                set_cover(&image, texture.as_ref());
            }
        }
        if current_path(&ui).as_ref() == Some(&path) {
            set_cover(&ui.bar.cover, texture.as_ref());
            theme::set_song_color(texture.as_ref().map(covers::average_color));
        }
        ui.thumbs.borrow_mut().insert(path, texture);
    });
}

fn current_path(ui: &Ui) -> Option<PathBuf> {
    let queue = ui.queue.borrow();
    Some(queue.current()?.borrow::<Track>().path.clone())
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
                for c in [&u.bar, &u.full] {
                    c.seek.set_value(secs);
                    c.position.set_label(&library::format_time(secs as u64));
                }
                update_lyrics(&u, secs);
                if let Some(m) = u.mpris.borrow().as_ref() {
                    mpris::set_position(m, secs);
                }
                count_play(&u, secs);
            }
            Event::Duration(secs) => {
                for c in [&u.bar, &u.full] {
                    c.seek.set_range(0.0, secs.max(1) as f64);
                    c.duration.set_label(&library::format_time(secs));
                }
                // Al retomar en pausa no llegan posiciones: la ponemos a mano.
                if let Some(pos) = u.resume_at.take() {
                    for c in [&u.bar, &u.full] {
                        c.seek.set_value(pos);
                    }
                    update_lyrics(&u, pos);
                    if let Some(m) = u.mpris.borrow().as_ref() {
                        mpris::set_position(m, pos);
                    }
                }
            }
            Event::Playing(playing) => {
                u.playing.set(playing);
                if playing {
                    u.errors_in_row.set(0);
                }
                if let Some(m) = u.mpris.borrow().as_ref() {
                    mpris::set_playing(m, playing);
                }
                let (icon, tip) = if playing {
                    ("media-playback-pause-symbolic", "Pausar")
                } else {
                    ("media-playback-start-symbolic", "Reproducir")
                };
                for c in [&u.bar, &u.full] {
                    c.play.set_icon_name(icon);
                    c.play.set_tooltip_text(Some(tip));
                }
            }
            Event::EndOfStream => next(&u, true),
            Event::SeekDone => u.seek_pending.set(None),
            Event::Error => {
                // Probablemente falta un códec: pasamos a la siguiente (como
                // mucho 3 seguidas, por si ninguna se puede reproducir).
                let n = u.errors_in_row.get() + 1;
                u.errors_in_row.set(n);
                if n <= 3 {
                    next(&u, false);
                } else {
                    u.player.stop();
                }
            }
        }
    });
    ui.bus_watch.replace(Some(guard));
}

fn seek_to(ui: &Ui, secs: f64) {
    // Mostramos el nuevo tiempo al instante e ignoramos las posiciones
    // antiguas que GStreamer aún tenga en cola hasta que confirme el seek.
    ui.seek_pending.set(Some(glib::monotonic_time()));
    for c in [&ui.bar, &ui.full] {
        c.seek.set_value(secs);
        c.position.set_label(&library::format_time(secs as u64));
    }
    update_lyrics(ui, secs);
    ui.player.seek_secs(secs);
    if let Some(m) = ui.mpris.borrow().as_ref() {
        mpris::seeked(m, secs);
    }
}

/// Empieza una cola con lo que se ve en la lista (respeta la búsqueda).
fn start_from_visible(ui: &Rc<Ui>, pos: usize) {
    start_queue(ui, pos, None);
}

/// `resume`: cargar en pausa en esa posición en vez de reproducir.
fn start_queue(ui: &Rc<Ui>, pos: usize, resume: Option<f64>) {
    let items: Vec<_> = (0..ui.visible.n_items())
        .filter_map(|i| ui.visible.item(i).and_downcast::<glib::BoxedAnyObject>())
        .collect();
    let start = if pos == usize::MAX {
        // Sin canción elegida: la primera o, en aleatorio, cualquiera.
        if ui.queue.borrow().shuffle() && !items.is_empty() {
            glib::random_int_range(0, items.len() as i32) as usize
        } else {
            0
        }
    } else {
        pos
    };
    start_list(ui, items, start, resume);
}

fn start_list(ui: &Rc<Ui>, items: Vec<glib::BoxedAnyObject>, start: usize, resume: Option<f64>) {
    ui.queue.borrow_mut().start(items, start);
    refresh_queue(ui);
    load_current(ui, resume);
}

/// Reproduce el elemento actual de la cola.
fn play_current(ui: &Rc<Ui>) {
    load_current(ui, None);
}

fn load_current(ui: &Rc<Ui>, resume: Option<f64>) {
    let Some(obj) = ui.queue.borrow().current().cloned() else {
        return;
    };
    let track = obj.borrow::<Track>();
    for c in [&ui.bar, &ui.full] {
        c.title.set_label(&track.title);
        c.artist.set_label(&track.artist);
    }
    let cached = ui.thumbs.borrow().get(&track.path).cloned();
    let thumb = cached.clone().flatten();
    set_cover(&ui.bar.cover, thumb.as_ref());
    // Color de la canción (temas «color de la canción»), de la miniatura.
    match cached {
        Some(t) => theme::set_song_color(t.as_ref().map(covers::average_color)),
        None => request_thumb(ui, track.path.clone()),
    }
    ui.full.show_cover(None);
    show_lyrics(ui, Vec::new());
    highlight_queue(ui);
    scroll_queue(ui);
    // Al retomar pasado el umbral, esa escucha ya se contó en su día.
    ui.counted.set(resume.is_some_and(|s| s >= 30.0));
    match resume {
        Some(secs) => {
            ui.player.load_paused(&track.path, secs);
            ui.resume_at.set(Some(secs));
            for c in [&ui.bar, &ui.full] {
                c.position.set_label(&library::format_time(secs as u64));
            }
        }
        None => ui.player.load_and_play(&track.path),
    }
    let serial = ui.track_serial.get() + 1;
    ui.track_serial.set(serial);
    if let Some(m) = ui.mpris.borrow().as_ref() {
        mpris::set_track(m, &track, serial, None);
    }
    let track_info = track.clone();

    // Carátula grande y letra, fuera del hilo de la interfaz.
    let path = track.path.clone();
    // Tope en píxeles reales para no gastar memoria en pantallas HiDPI.
    let size = (BIG * ui.window.scale_factor()).min(1024);
    let ui = ui.clone();
    glib::spawn_future_local(async move {
        let p = path.clone();
        let Ok((mut cover, lines)) =
            gio::spawn_blocking(move || (covers::load(&p, size), lyrics::load(&p))).await
        else {
            return;
        };
        if current_path(&ui).as_ref() != Some(&path) {
            return;
        }
        ui.full.show_cover(cover.as_ref());
        // La carátula anterior ya se soltó: devuelve esa memoria.
        library::release_free_memory();
        let need_lyrics = lines.is_empty();
        show_lyrics(&ui, lines);

        // Lo que falte, de internet (solo si el usuario lo activó).
        if online::enabled() && (cover.is_none() || need_lyrics) {
            let t = track_info.clone();
            let need_cover = cover.is_none();
            let Ok((online_cover, online_lyrics)) = gio::spawn_blocking(move || {
                let c = need_cover
                    .then(|| online::cover(&t).and_then(|d| covers::decode(d, size)))
                    .flatten();
                let l = need_lyrics.then(|| online::lyrics(&t)).flatten();
                (c, l)
            })
            .await
            else {
                return;
            };
            if current_path(&ui).as_ref() != Some(&path) {
                return;
            }
            if let Some(c) = online_cover {
                ui.full.show_cover(Some(&c));
                cover = Some(c);
            }
            if let Some(text) = online_lyrics {
                show_lyrics(&ui, lyrics::parse(&text));
            }
        }
        // GNOME necesita la carátula como archivo: la guardamos en la caché
        // alternando dos nombres para que note el cambio.
        if let (Some(cover), Some(m)) = (cover, ui.mpris.borrow().as_ref()) {
            let art = glib::user_cache_dir()
                .join("opensourcemusic")
                .join(format!("cover-{}.png", serial % 2));
            let saved = art
                .parent()
                .map(std::fs::create_dir_all)
                .is_some_and(|r| r.is_ok())
                && cover.save_to_png(&art).is_ok();
            if saved {
                mpris::set_track(m, &track_info, serial, Some(&art));
            }
        }
    });
}

/// Rehace la lista del panel «Cola».
fn refresh_queue(ui: &Ui) {
    let items: Vec<glib::Object> = ui
        .queue
        .borrow()
        .items()
        .iter()
        .map(|o| o.clone().upcast())
        .collect();
    ui.queue_store.splice(0, ui.queue_store.n_items(), &items);
    highlight_queue(ui);
    scroll_queue(ui);
}

/// Marca la canción que suena en las filas visibles de la cola.
fn highlight_queue(ui: &Ui) {
    let pos = ui.queue.borrow().pos();
    let mut child = ui.queue_list.first_child();
    while let Some(item) = child {
        if let Some(row) = item.first_child() {
            let index = row.widget_name().parse::<usize>().ok();
            mark_queue_row(&row, index.is_some() && index == pos);
        }
        child = item.next_sibling();
    }
}

fn mark_queue_row(row: &gtk::Widget, current: bool) {
    if current {
        row.add_css_class("current");
    } else {
        row.remove_css_class("current");
    }
    if let Some(icon) = row.last_child() {
        icon.set_visible(current);
    }
}

fn scroll_queue(ui: &Ui) {
    let pos = ui.queue.borrow().pos();
    if let Some(pos) = pos.filter(|&p| (p as u32) < ui.queue_store.n_items()) {
        ui.queue_list
            .scroll_to(pos as u32, gtk::ListScrollFlags::NONE, None);
    }
}

fn queue_factory(ui: &Rc<Ui>) -> gtk::SignalListItemFactory {
    let factory = gtk::SignalListItemFactory::new();
    factory.connect_setup(|_, item| {
        let item = item.downcast_ref::<gtk::ListItem>().unwrap();
        let cover = gtk::Image::builder()
            .pixel_size(QUEUE_THUMB)
            .overflow(gtk::Overflow::Hidden)
            .build();
        cover.add_css_class("cover");
        let title = ellipsized();
        title.add_css_class("queue-title");
        let artist = ellipsized();
        artist.add_css_class("dim-label");
        let text = gtk::Box::new(gtk::Orientation::Vertical, 2);
        text.set_hexpand(true);
        text.set_valign(gtk::Align::Center);
        text.append(&title);
        text.append(&artist);
        let playing = gtk::Image::from_icon_name("media-playback-start-symbolic");
        playing.add_css_class("queue-playing");
        playing.set_visible(false);
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 16);
        row.set_margin_top(6);
        row.set_margin_bottom(6);
        row.set_margin_start(6);
        row.set_margin_end(12);
        append_all(
            &row,
            &[cover.upcast_ref(), text.upcast_ref(), playing.upcast_ref()],
        );
        item.set_child(Some(&row));
    });
    let ui = Rc::downgrade(ui);
    factory.connect_bind(move |_, item| {
        let Some(ui) = ui.upgrade() else { return };
        let item = item.downcast_ref::<gtk::ListItem>().unwrap();
        let obj = item.item().and_downcast::<glib::BoxedAnyObject>().unwrap();
        let track = obj.borrow::<Track>();
        let row = item.child().unwrap();
        let cover = row.first_child().unwrap();
        let text = cover.next_sibling().unwrap();
        let title = text.first_child().unwrap();
        set_label(&title, &track.title);
        set_label(&title.next_sibling().unwrap(), &track.artist);
        row.set_widget_name(&item.position().to_string());
        let current = ui.queue.borrow().pos() == Some(item.position() as usize);
        mark_queue_row(&row, current);
        show_thumb(&ui, cover.downcast_ref().unwrap(), track.path.clone());
    });
    factory
}

fn set_shuffle(ui: &Ui, on: bool) {
    if ui.queue.borrow().shuffle() == on {
        return;
    }
    ui.queue.borrow_mut().set_shuffle(on);
    if let Some(m) = ui.mpris.borrow().as_ref() {
        mpris::set_shuffle(m, on);
    }
    // Mantén los dos botones (barra y hoja) iguales.
    for c in [&ui.bar, &ui.full] {
        c.shuffle.set_active(on);
    }
    refresh_queue(ui);
}

fn set_repeat(ui: &Ui, mode: Repeat) {
    ui.queue.borrow_mut().repeat = mode;
    if let Some(m) = ui.mpris.borrow().as_ref() {
        mpris::set_repeat(m, mode);
    }
    let (icon, tip) = match mode {
        Repeat::Off => ("media-playlist-consecutive-symbolic", "Repetir: no"),
        Repeat::All => ("media-playlist-repeat-symbolic", "Repetir: todas"),
        Repeat::One => (
            "media-playlist-repeat-song-symbolic",
            "Repetir: esta canción",
        ),
    };
    for c in [&ui.bar, &ui.full] {
        c.repeat.set_icon_name(icon);
        c.repeat.set_tooltip_text(Some(tip));
    }
}

fn show_lyrics(ui: &Ui, lines: Vec<Line>) {
    ui.lyrics_list.remove_all();
    for line in &lines {
        let label = gtk::Label::builder()
            .label(&line.text)
            .xalign(0.0)
            .wrap(true)
            .build();
        label.add_css_class("lyric");
        ui.lyrics_list.append(&label);
    }
    ui.lyric_index.set(None);
    ui.lyrics_scroll.vadjustment().set_value(0.0);
    ui.lyrics.replace(lines);
    update_lyrics(ui, ui.bar.seek.value());
}

/// Resalta la línea que suena y la mantiene visible.
fn update_lyrics(ui: &Ui, secs: f64) {
    if let Some(k) = ui.karaoke.get().filter(|k| k.is_visible()) {
        k.update(&ui.lyrics.borrow(), secs);
    }
    let index = ui
        .lyrics
        .borrow()
        .iter()
        .rposition(|l| l.time.is_some_and(|t| t <= secs + 0.15));
    if index == ui.lyric_index.get() {
        return;
    }
    if let Some(row) = ui.lyric_index.get().and_then(|i| lyric_label(ui, i)) {
        row.remove_css_class("current");
    }
    ui.lyric_index.set(index);
    // Líneas ya cantadas (en los temas de canción se ven en blanco tenue).
    let mut i = 0;
    while let Some(row) = ui.lyrics_list.row_at_index(i) {
        if let Some(l) = row.child() {
            if index.is_some_and(|c| (i as usize) < c) {
                l.add_css_class("sung");
            } else {
                l.remove_css_class("sung");
            }
        }
        i += 1;
    }
    let Some(label) = index.and_then(|i| lyric_label(ui, i)) else {
        return;
    };
    label.add_css_class("current");
    scroll_to_lyric(ui, true);
}

/// Centra la línea actual en el panel de letra (también al abrir la hoja,
/// porque con la hoja cerrada el panel no tiene tamaño).
fn scroll_to_lyric(ui: &Ui, animate: bool) {
    let Some(label) = ui.lyric_index.get().and_then(|i| lyric_label(ui, i)) else {
        return;
    };
    let Some(point) = label.compute_point(&ui.lyrics_list, &graphene::Point::zero()) else {
        return;
    };
    let adj = ui.lyrics_scroll.vadjustment();
    let center = point.y() as f64 + label.height() as f64 / 2.0;
    let target = (center - adj.page_size() / 2.0).clamp(adj.lower(), adj.upper() - adj.page_size());
    if let Some(old) = ui.lyric_anim.take() {
        old.skip();
    }
    if !animate || !ui.lyrics_scroll.is_mapped() {
        adj.set_value(target);
        return;
    }
    // Desplazamiento suave hasta la nueva línea.
    let anim = adw::TimedAnimation::builder()
        .widget(&ui.lyrics_scroll)
        .value_from(adj.value())
        .value_to(target)
        .duration(350)
        .easing(adw::Easing::EaseOutCubic)
        .target(&adw::PropertyAnimationTarget::new(&adj, "value"))
        .build();
    anim.play();
    ui.lyric_anim.replace(Some(anim));
}

fn lyric_label(ui: &Ui, index: usize) -> Option<gtk::Widget> {
    ui.lyrics_list.row_at_index(index as i32)?.child()
}

fn toggle_play(ui: &Rc<Ui>) {
    if ui.queue.borrow().current().is_none() {
        start_from_visible(ui, usize::MAX);
    } else if ui.playing.get() {
        ui.player.pause();
    } else {
        ui.player.play();
    }
}

/// `auto`: la canción terminó sola (no a mano).
fn next(ui: &Rc<Ui>, auto: bool) {
    if ui.queue.borrow().current().is_none() {
        return start_from_visible(ui, usize::MAX);
    }
    let has_next = ui.queue.borrow_mut().next(auto).is_some();
    if has_next {
        play_current(ui);
    } else {
        ui.player.stop();
        if let Some(m) = ui.mpris.borrow().as_ref() {
            mpris::set_stopped(m);
        }
    }
}

/// Si la canción va por más de 3 s, vuelve al principio; si no, la anterior.
fn prev(ui: &Rc<Ui>) {
    if ui.bar.seek.value() > 3.0 {
        return seek_to(ui, 0.0);
    }
    if ui.queue.borrow_mut().prev().is_some() {
        play_current(ui);
    }
}

#[cfg(not(windows))]
fn start_mpris(ui: &Rc<Ui>) {
    let ui = ui.clone();
    glib::spawn_future_local(async move {
        let Some(m) = mpris::start().await else {
            return;
        };
        let w = Rc::downgrade(&ui);
        // Cada callback recibe la Ui débil para no crear ciclos.
        let on = move |f: fn(&Rc<Ui>)| {
            let w = w.clone();
            move |_: &mpris_server::Player| {
                if let Some(u) = w.upgrade() {
                    f(&u)
                }
            }
        };
        m.connect_play_pause(on(toggle_play));
        m.connect_play(on(|u| {
            if !u.playing.get() {
                toggle_play(u)
            }
        }));
        m.connect_pause(on(|u| u.player.pause()));
        m.connect_stop(on(|u| u.player.stop()));
        m.connect_next(on(|u| next(u, false)));
        m.connect_previous(on(prev));
        m.connect_raise(on(|u| u.window.present()));
        // Cerrar la ventana guarda el estado (close-request).
        m.connect_quit(on(|u| u.window.close()));
        let w = Rc::downgrade(&ui);
        m.connect_seek(move |_, offset| {
            if let Some(u) = w.upgrade() {
                let secs = u.bar.seek.value() + offset.as_micros() as f64 / 1e6;
                seek_to(&u, secs.clamp(0.0, u.bar.seek.adjustment().upper()));
            }
        });
        let w = Rc::downgrade(&ui);
        m.connect_set_position(move |_, _, time| {
            if let Some(u) = w.upgrade() {
                seek_to(&u, time.as_micros() as f64 / 1e6);
            }
        });
        let w = Rc::downgrade(&ui);
        m.connect_set_volume(move |_, level| {
            if let Some(u) = w.upgrade() {
                set_volume(&u, level);
            }
        });
        let w = Rc::downgrade(&ui);
        m.connect_set_shuffle(move |_, on| {
            if let Some(u) = w.upgrade() {
                set_shuffle(&u, on);
            }
        });
        let w = Rc::downgrade(&ui);
        m.connect_set_loop_status(move |_, status| {
            if let Some(u) = w.upgrade() {
                set_repeat(&u, mpris::repeat_from(status));
            }
        });
        ui.mpris.replace(Some(m));
        sync_mpris(&ui);
    });
}

/// Windows: controles multimedia del sistema. Necesitan la ventana ya creada.
#[cfg(windows)]
fn start_mpris(ui: &Rc<Ui>) {
    let w = Rc::downgrade(ui);
    let start = move |window: &adw::ApplicationWindow| {
        let Some(u) = w.upgrade() else {
            return;
        };
        if u.mpris.borrow().is_some() {
            return;
        }
        let w = w.clone();
        let m = mpris::start(window.upcast_ref(), move |command| {
            let Some(u) = w.upgrade() else {
                return;
            };
            match command {
                mpris::Command::Play => {
                    if !u.playing.get() {
                        toggle_play(&u)
                    }
                }
                mpris::Command::Pause => u.player.pause(),
                mpris::Command::Toggle => toggle_play(&u),
                mpris::Command::Stop => u.player.stop(),
                mpris::Command::Next => next(&u, false),
                mpris::Command::Previous => prev(&u),
                mpris::Command::SeekBy(offset) => {
                    let secs = u.bar.seek.value() + offset;
                    seek_to(&u, secs.clamp(0.0, u.bar.seek.adjustment().upper()));
                }
                mpris::Command::SetPosition(secs) => seek_to(&u, secs),
            }
        });
        if let Some(m) = m {
            u.mpris.replace(Some(m));
            sync_mpris(&u);
        }
    };
    if ui.window.is_realized() {
        start(&ui.window);
    } else {
        ui.window.connect_realize(start);
    }
}

/// Publica en MPRIS el estado actual (p. ej. la canción restaurada antes de
/// que el servicio D-Bus estuviera listo).
fn sync_mpris(ui: &Ui) {
    let Some(m) = ui.mpris.borrow().clone() else {
        return;
    };
    let queue = ui.queue.borrow();
    mpris::set_shuffle(&m, queue.shuffle());
    mpris::set_volume(&m, ui.volume.value());
    mpris::set_repeat(&m, queue.repeat);
    if let Some(obj) = queue.current() {
        mpris::set_track(&m, &obj.borrow::<Track>(), ui.track_serial.get(), None);
        mpris::set_playing(&m, ui.playing.get());
        mpris::set_position(
            &m,
            ui.resume_at.get().unwrap_or_else(|| ui.bar.seek.value()),
        );
    }
}

/// Atajos de teclado. Espacio y las flechas no actúan mientras se escribe.
fn add_shortcuts(ui: &Rc<Ui>) {
    let controller = gtk::ShortcutController::new();
    controller.set_propagation_phase(gtk::PropagationPhase::Capture);
    let add = |accel: &str, f: fn(&Rc<Ui>), skip_when_typing: bool| {
        let w = Rc::downgrade(ui);
        let action = gtk::CallbackAction::new(move |_, _| {
            let Some(u) = w.upgrade() else {
                return glib::Propagation::Proceed;
            };
            let typing = gtk::prelude::GtkWindowExt::focus(&u.window)
                .is_some_and(|f| f.is::<gtk::Text>() || f.is::<gtk::Editable>());
            if skip_when_typing && typing {
                return glib::Propagation::Proceed;
            }
            f(&u);
            glib::Propagation::Stop
        });
        controller.add_shortcut(gtk::Shortcut::new(
            gtk::ShortcutTrigger::parse_string(accel),
            Some(action),
        ));
    };
    add("space", toggle_play, true);
    add("<Control>Right", |u| next(u, false), false);
    add("<Control>Left", prev, false);
    add("<Shift>Right", |u| seek_by(u, 10.0), true);
    add("<Shift>Left", |u| seek_by(u, -10.0), true);
    add(
        "<Control>s",
        |u| set_shuffle(u, !u.queue.borrow().shuffle()),
        false,
    );
    add(
        "<Control>r",
        |u| set_repeat(u, u.queue.borrow().repeat.cycle()),
        false,
    );
    add(
        "<Control>f",
        |u| {
            u.search_entry.grab_focus();
        },
        false,
    );
    add(
        "Escape",
        |u| {
            if u.sheet.is_open() {
                u.sheet.set_open(false)
            } else {
                u.search_entry.set_text("")
            }
        },
        false,
    );
    add(
        "<Control>l",
        |u| u.sheet.set_open(!u.sheet.is_open()),
        false,
    );
    add("<Control>o", choose_folder, false);
    add("<Control>k", open_karaoke, false);
    add("<Control>q", |u| u.window.close(), false);
    ui.window.add_controller(controller);
}

fn seek_by(ui: &Rc<Ui>, delta: f64) {
    if ui.queue.borrow().current().is_some() {
        let max = ui.bar.seek.adjustment().upper();
        seek_to(ui, (ui.bar.seek.value() + delta).clamp(0.0, max));
    }
}

fn active_kind(ui: &Ui) -> Option<Kind> {
    match ui.tabs.active_name()?.as_str() {
        "albums" => Some(Kind::Album),
        "artists" => Some(Kind::Artist),
        "playlists" => Some(Kind::Playlist),
        _ => None,
    }
}

/// Muestra la página que toca según la pestaña y el grupo abierto.
fn show_view(ui: &Rc<Ui>) {
    if ui.store.n_items() == 0 {
        if ui.stack.visible_child_name().as_deref() != Some("loading") {
            ui.stack.set_visible_child_name("empty");
        }
        return;
    }
    let open = ui.group_filter.borrow().clone();
    ui.group_header.set_visible(open.is_some());
    match (active_kind(ui), open) {
        (Some(_), Some(_)) => {
            ui.stack.set_visible_child_name("list");
        }
        (Some(kind), None) => {
            build_groups(ui, kind);
            ui.stack.set_visible_child_name("groups");
        }
        (None, _) if ui.tabs.active_name().as_deref() == Some("top") => {
            refresh_top(ui);
            ui.stack.set_visible_child_name("top");
        }
        (None, _) => ui.stack.set_visible_child_name("list"),
    }
}

/// Construye los grupos solo cuando se abre la pestaña (y tras reescanear).
fn build_groups(ui: &Ui, kind: Kind) {
    if ui.groups_kind.get() == Some(kind) {
        return;
    }
    let items: Vec<_> = (0..ui.store.n_items())
        .filter_map(|i| ui.store.item(i).and_downcast::<glib::BoxedAnyObject>())
        .collect();
    let groups = if kind == Kind::Playlist {
        playlist_groups(ui, &items)
    } else {
        let tracks: Vec<_> = items.iter().map(|o| o.borrow::<Track>()).collect();
        groups::build(kind, tracks.iter().map(|t| &**t))
    };
    let objs: Vec<_> = groups.into_iter().map(glib::BoxedAnyObject::new).collect();
    ui.groups_store.splice(0, ui.groups_store.n_items(), &objs);
    ui.groups_kind.set(Some(kind));
}

fn open_group(ui: &Rc<Ui>, pos: u32) {
    let (Some(kind), Some(obj)) = (
        active_kind(ui),
        ui.groups_visible
            .item(pos)
            .and_downcast::<glib::BoxedAnyObject>(),
    ) else {
        return;
    };
    let (name, key) = {
        let group = obj.borrow::<Group>();
        (group.name.clone(), group.key.clone())
    };
    // El filtro compara claves; la cabecera muestra el nombre.
    ui.group_title.set_label(&name);
    if kind == Kind::Playlist {
        let order = ui
            .playlists
            .borrow()
            .iter()
            .find(|p| p.name == name)
            .map(|p| {
                // Si una canción se repite, cuenta su primera aparición.
                let mut order = HashMap::new();
                for (i, path) in p.paths.iter().enumerate() {
                    order.entry(path.clone()).or_insert(i);
                }
                order
            })
            .unwrap_or_default();
        ui.playlist_order.replace(order);
    }
    ui.group_filter.replace(Some((kind, key)));
    ui.filter.changed(gtk::FilterChange::Different);
    ui.sorter.changed(gtk::SorterChange::Different);
    show_view(ui);
}

fn close_group(ui: &Rc<Ui>) {
    ui.group_filter.replace(None);
    ui.playlist_order.borrow_mut().clear();
    ui.filter.changed(gtk::FilterChange::LessStrict);
    ui.sorter.changed(gtk::SorterChange::Different);
    show_view(ui);
}

fn group_factory(ui: &Rc<Ui>) -> gtk::SignalListItemFactory {
    let factory = gtk::SignalListItemFactory::new();
    factory.connect_setup(|_, item| {
        let item = item.downcast_ref::<gtk::ListItem>().unwrap();
        let cover = row_cover();
        let title = ellipsized();
        title.add_css_class("row-title");
        let detail = ellipsized();
        detail.add_css_class("dim-label");
        let text = gtk::Box::new(gtk::Orientation::Vertical, 2);
        text.set_hexpand(true);
        text.set_valign(gtk::Align::Center);
        text.append(&title);
        text.append(&detail);
        let count = dim_label("");
        count.add_css_class("numeric");
        let row = song_row_box();
        append_all(
            &row,
            &[cover.upcast_ref(), text.upcast_ref(), count.upcast_ref()],
        );
        item.set_child(Some(&row));
    });
    let ui = Rc::downgrade(ui);
    factory.connect_bind(move |_, item| {
        let Some(ui) = ui.upgrade() else { return };
        let item = item.downcast_ref::<gtk::ListItem>().unwrap();
        let obj = item.item().and_downcast::<glib::BoxedAnyObject>().unwrap();
        let group = obj.borrow::<Group>();
        let row = item.child().unwrap();
        let cover = row.first_child().unwrap();
        let text = cover.next_sibling().unwrap();
        let count = text.next_sibling().unwrap();
        let title = text.first_child().unwrap();
        let detail = title.next_sibling().unwrap();
        set_label(&title, &group.name);
        set_label(&detail, &group.detail);
        detail.set_visible(!group.detail.is_empty());
        let n = group.count;
        set_label(
            &count,
            &format!("{n} {}", if n == 1 { "canción" } else { "canciones" }),
        );

        // Carátula de la primera canción, compartiendo la caché de miniaturas.
        let cover = cover.downcast::<gtk::Image>().unwrap();
        let Some(first) = ui
            .store
            .item(group.first as u32)
            .and_downcast::<glib::BoxedAnyObject>()
        else {
            return;
        };
        let path = first.borrow::<Track>().path.clone();
        show_thumb(&ui, &cover, path);
    });
    factory
}

/// Cuenta la canción como escuchada al pasar 30 s (o la mitad si es corta).
fn count_play(ui: &Ui, secs: f64) {
    if ui.counted.get() || !ui.playing.get() {
        return;
    }
    let queue = ui.queue.borrow();
    let Some(obj) = queue.current() else { return };
    let track = obj.borrow::<Track>();
    let threshold = (track.duration_secs as f64 / 2.0).clamp(1.0, 30.0);
    if secs >= threshold {
        ui.counted.set(true);
        stats::record(&track.path);
    }
}

/// Rehace el ranking de la pestaña Top (solo cuando está a la vista).
fn refresh_top(ui: &Rc<Ui>) {
    let days = match ui.top_period.active_name().as_deref() {
        Some("week") => Some(7),
        Some("month") => Some(30),
        _ => None,
    };
    let by_path: HashMap<PathBuf, glib::BoxedAnyObject> = (0..ui.store.n_items())
        .filter_map(|i| ui.store.item(i).and_downcast::<glib::BoxedAnyObject>())
        .map(|o| {
            let path = o.borrow::<Track>().path.clone();
            (path, o)
        })
        .collect();
    let ranked: Vec<_> = stats::top(days, 50)
        .into_iter()
        .filter_map(|(path, n)| Some((by_path.get(&path)?.clone(), n)))
        .collect();

    ui.top_list.remove_all();
    for (i, (obj, n)) in ranked.iter().enumerate() {
        let track = obj.borrow::<Track>();
        let rank = dim_label(&(i + 1).to_string());
        rank.add_css_class("numeric");
        rank.add_css_class("rank");
        let cover = row_cover();
        show_thumb(ui, &cover, track.path.clone());
        let title = ellipsized();
        title.set_label(&track.title);
        title.add_css_class("row-title");
        let artist = ellipsized();
        artist.set_label(&track.artist);
        artist.add_css_class("dim-label");
        let text = gtk::Box::new(gtk::Orientation::Vertical, 2);
        text.set_hexpand(true);
        text.set_valign(gtk::Align::Center);
        text.append(&title);
        text.append(&artist);
        let count = dim_label(&format!("{n} {}", if *n == 1 { "vez" } else { "veces" }));
        count.add_css_class("numeric");
        let row = song_row_box();
        append_all(
            &row,
            &[
                rank.upcast_ref(),
                cover.upcast_ref(),
                text.upcast_ref(),
                count.upcast_ref(),
            ],
        );
        ui.top_list.append(&row);
    }
    ui.top_items
        .replace(ranked.into_iter().map(|(o, _)| o).collect());
}

fn open_karaoke(ui: &Rc<Ui>) {
    let karaoke = ui.karaoke.get_or_init(|| Karaoke::new(&ui.window));
    karaoke.update(&ui.lyrics.borrow(), ui.bar.seek.value());
    karaoke.present();
}

/// Menú de opciones: de momento, la búsqueda en internet (apagada por defecto).
fn settings_menu() -> gtk::MenuButton {
    let switch = gtk::Switch::builder()
        .active(online::enabled())
        .valign(gtk::Align::Center)
        .build();
    switch.connect_active_notify(|s| online::set_enabled(s.is_active()));
    let title = gtk::Label::builder()
        .label("Buscar letras y carátulas en internet")
        .xalign(0.0)
        .build();
    let detail = gtk::Label::builder()
        .label("Solo si faltan. Usa LRCLIB y MusicBrainz y\nguarda lo encontrado en tu equipo.")
        .xalign(0.0)
        .build();
    detail.add_css_class("dim-label");
    detail.add_css_class("caption");
    let text = gtk::Box::new(gtk::Orientation::Vertical, 2);
    text.set_hexpand(true);
    text.append(&title);
    text.append(&detail);
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    row.set_margin_top(6);
    row.set_margin_bottom(6);
    row.set_margin_start(6);
    row.set_margin_end(6);
    row.append(&text);
    row.append(&switch);
    let content = gtk::Box::new(gtk::Orientation::Vertical, 6);
    content.append(&appearance_section());
    content.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    content.append(&row);
    gtk::MenuButton::builder()
        .icon_name("open-menu-symbolic")
        .tooltip_text("Opciones")
        .popover(&gtk::Popover::builder().child(&content).build())
        .build()
}

/// Color de acento (círculos) y modo claro/oscuro; se guardan al cambiar.
fn appearance_section() -> gtk::Box {
    let current = theme::current();
    let swatches = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    swatches.set_halign(gtk::Align::Center);
    let mut first: Option<gtk::ToggleButton> = None;
    let ids = theme::THEMES
        .iter()
        .map(|t| (t.0, t.1))
        .chain(theme::SONG_THEMES.iter().copied());
    for (id, name) in ids {
        let b = gtk::ToggleButton::builder()
            .tooltip_text(name)
            .css_classes(["swatch", id])
            .valign(gtk::Align::Center)
            .build();
        b.update_property(&[gtk::accessible::Property::Label(name)]);
        if let Some(f) = &first {
            b.set_group(Some(f));
        } else {
            first = Some(b.clone());
        }
        b.set_active(current.accent == id);
        b.connect_toggled(move |b| {
            if b.is_active() {
                let mut t = theme::current();
                t.accent = id.into();
                theme::set(t);
            }
        });
        swatches.append(&b);
    }

    let scheme = adw::ToggleGroup::new();
    scheme.add_css_class("round");
    for (s, label) in [
        (Scheme::System, "Sistema"),
        (Scheme::Light, "Claro"),
        (Scheme::Dark, "Oscuro"),
    ] {
        scheme.add(adw::Toggle::builder().name(s.id()).label(label).build());
    }
    scheme.set_active_name(Some(current.scheme.id()));
    scheme.connect_active_name_notify(|g| {
        if let Some(name) = g.active_name() {
            let mut t = theme::current();
            t.scheme = Scheme::from_id(&name);
            theme::set(t);
        }
    });

    let title = gtk::Label::builder().label("Color").xalign(0.0).build();
    title.add_css_class("heading");
    let section = gtk::Box::new(gtk::Orientation::Vertical, 10);
    section.set_margin_top(6);
    section.set_margin_start(6);
    section.set_margin_end(6);
    section.append(&title);
    section.append(&swatches);
    section.append(&scheme);
    section
}

fn set_volume(ui: &Ui, level: f64) {
    let level = level.clamp(0.0, 1.0);
    ui.player.set_volume(level);
    if (ui.volume.value() - level).abs() > 1e-3 {
        ui.volume.set_value(level);
    }
    let icon = match level {
        l if l <= 0.0 => "audio-volume-muted-symbolic",
        l if l < 0.34 => "audio-volume-low-symbolic",
        l if l < 0.67 => "audio-volume-medium-symbolic",
        _ => "audio-volume-high-symbolic",
    };
    ui.volume_button.set_icon_name(icon);
    if let Some(m) = ui.mpris.borrow().as_ref() {
        mpris::set_volume(m, level);
    }
}

/// Vigila la carpeta (y subcarpetas) y reescanea 2 s después del último
/// cambio de un archivo de audio o carpeta.
fn watch_folder(ui: &Rc<Ui>) {
    let dir = library::music_dir();
    let monitors: Vec<_> = library::dirs(&dir)
        .into_iter()
        .filter_map(|d| {
            gio::File::for_path(d)
                .monitor_directory(gio::FileMonitorFlags::WATCH_MOVES, gio::Cancellable::NONE)
                .ok()
        })
        .collect();
    for monitor in &monitors {
        let w = Rc::downgrade(ui);
        monitor.connect_changed(move |_, file, other, event| {
            use gio::FileMonitorEvent as E;
            if !matches!(
                event,
                E::Created | E::Deleted | E::MovedIn | E::MovedOut | E::Renamed
            ) {
                return;
            }
            let relevant = [Some(file), other].into_iter().flatten().any(|f| {
                f.path().is_some_and(|p| {
                    library::is_audio_path(&p)
                        || p.extension().is_none()
                        || p.extension().is_some_and(|e| {
                            matches!(e.to_str(), Some("lrc" | "srt" | "vtt" | "m3u" | "m3u8"))
                        })
                })
            });
            let Some(u) = w.upgrade() else { return };
            if !relevant {
                return;
            }
            if let Some(id) = u.rescan_timer.take() {
                id.remove();
            }
            let w = Rc::downgrade(&u);
            let id = glib::timeout_add_local_once(std::time::Duration::from_secs(2), move || {
                if let Some(u) = w.upgrade() {
                    u.rescan_timer.replace(None);
                    load_library(u);
                }
            });
            u.rescan_timer.replace(Some(id));
        });
    }
    ui.monitors.replace(monitors);
}

/// Una fila por lista .m3u con las canciones que están en la biblioteca.
fn playlist_groups(ui: &Ui, items: &[glib::BoxedAnyObject]) -> Vec<Group> {
    let index: HashMap<PathBuf, usize> = items
        .iter()
        .enumerate()
        .map(|(i, o)| (o.borrow::<Track>().path.clone(), i))
        .collect();
    ui.playlists
        .borrow()
        .iter()
        .filter_map(|p| {
            let present: Vec<usize> = p
                .paths
                .iter()
                .filter_map(|x| index.get(x).copied())
                .collect();
            Some(Group {
                key: String::new(),
                name: p.name.clone(),
                detail: String::new(),
                count: present.len(),
                first: *present.first()?,
            })
        })
        .collect()
}
