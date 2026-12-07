//! Columna izquierda de «Reproduciendo ahora»: carátula cuadrada lo más
//! grande que quepa y, debajo, los controles con el mismo ancho. Todo queda
//! centrado en su mitad de la ventana. Pide poco tamaño mínimo para que la
//! letra o la cola de la derecha siempre tengan su mitad.

use gtk::glib;
use gtk::prelude::*;
use gtk::subclass::prelude::*;

/// Separación entre la carátula y los controles.
const GAP: i32 = 24;
/// Ancho máximo de carátula y controles.
const MAX_SIDE: i32 = 760;

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct CoverColumn;

    #[glib::object_subclass]
    impl ObjectSubclass for CoverColumn {
        const NAME: &'static str = "OsmCoverColumn";
        type Type = super::CoverColumn;
        type ParentType = gtk::Widget;
    }

    impl ObjectImpl for CoverColumn {
        fn dispose(&self) {
            while let Some(child) = self.obj().first_child() {
                child.unparent();
            }
        }
    }

    impl WidgetImpl for CoverColumn {
        fn measure(&self, orientation: gtk::Orientation, _for_size: i32) -> (i32, i32, i32, i32) {
            let Some(controls) = self.obj().last_child() else {
                return (0, 0, -1, -1);
            };
            let (min, nat, _, _) = controls.measure(orientation, -1);
            match orientation {
                gtk::Orientation::Horizontal => (min, nat.max(MAX_SIDE), -1, -1),
                _ => (min + GAP, nat + GAP + MAX_SIDE, -1, -1),
            }
        }

        fn size_allocate(&self, width: i32, height: i32, _baseline: i32) {
            let obj = self.obj();
            let (Some(cover), Some(controls)) = (obj.first_child(), obj.last_child()) else {
                return;
            };
            let (ctrl_min_w, _, _, _) = controls.measure(gtk::Orientation::Horizontal, -1);
            // GTK pide medir antes de asignar tamaño (la carátula puede encogerse).
            cover.measure(gtk::Orientation::Horizontal, -1);
            let side = width.min(height - GAP - 1).clamp(0, MAX_SIDE);
            let ctrl_w = side.max(ctrl_min_w).min(width);
            let (_, ctrl_h, _, _) = controls.measure(gtk::Orientation::Vertical, ctrl_w);
            // Si no cabe todo, encoge la carátula.
            let side = side.min(height - GAP - ctrl_h).max(0);
            let ctrl_w = side.max(ctrl_min_w).min(width);
            let total = side + GAP + ctrl_h;
            let top = ((height - total) / 2).max(0);
            cover.size_allocate(
                &gtk::Allocation::new((width - side) / 2, top, side, side),
                -1,
            );
            controls.size_allocate(
                &gtk::Allocation::new((width - ctrl_w) / 2, top + side + GAP, ctrl_w, ctrl_h),
                -1,
            );
        }
    }
}

glib::wrapper! {
    pub struct CoverColumn(ObjectSubclass<imp::CoverColumn>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl CoverColumn {
    pub fn new(cover: &impl IsA<gtk::Widget>, controls: &impl IsA<gtk::Widget>) -> Self {
        let column: Self = glib::Object::new();
        cover.set_parent(&column);
        controls.set_parent(&column);
        column
    }
}
