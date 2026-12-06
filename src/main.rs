mod covers;
mod fill;
mod groups;
mod karaoke;
mod library;
mod lyrics;
mod mpris;
mod online;
mod player;
mod playlists;
mod queue;
mod state;
mod stats;
mod theme;
mod ui;

use adw::prelude::*;
use gtk::glib;

pub const APP_ID: &str = "io.github.ritzy0891.Opensourcemusic";

fn main() -> glib::ExitCode {
    low_memory_rendering();
    gst::init().expect("No se pudo iniciar GStreamer");

    let app = adw::Application::builder().application_id(APP_ID).build();
    app.connect_startup(|_| gtk::Window::set_default_icon_name(APP_ID));
    app.connect_activate(ui::build_window);
    app.run()
}

/// Para una lista y unos botones basta con dibujar en CPU (cairo). Así no se
/// cargan Mesa/LLVM ni los drivers de Vulkan, que suponen ~30 MB de RAM.
/// Se puede forzar otro renderizador con GSK_RENDERER=vulkan, por ejemplo.
fn low_memory_rendering() {
    let unset = |var| std::env::var_os(var).is_none();
    // SAFETY: se ejecuta al principio de main, antes de crear ningún hilo.
    unsafe {
        if unset("GSK_RENDERER") {
            std::env::set_var("GSK_RENDERER", "cairo");
            if unset("GDK_DISABLE") {
                std::env::set_var("GDK_DISABLE", "gl,vulkan");
            }
        }
    }
}
