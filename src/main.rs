mod library;
mod player;
mod ui;

use adw::prelude::*;
use gtk::glib;

const APP_ID: &str = "io.github.ritzy0891.Opensourcemusic";

fn main() -> glib::ExitCode {
    gst::init().expect("No se pudo iniciar GStreamer");

    let app = adw::Application::builder().application_id(APP_ID).build();
    app.connect_activate(ui::build_window);
    app.run()
}
