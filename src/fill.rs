//! Contenedor que pide «toda la altura posible». AdwBottomSheet le da a la
//! hoja su altura natural; con esto la hoja «Reproduciendo ahora» sube hasta
//! arriba en lugar de quedarse a media pantalla.

use gtk::glib;
use gtk::prelude::*;
use gtk::subclass::prelude::*;

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct FillBin;

    #[glib::object_subclass]
    impl ObjectSubclass for FillBin {
        const NAME: &'static str = "OsmFillBin";
        type Type = super::FillBin;
        type ParentType = gtk::Widget;
    }

    impl ObjectImpl for FillBin {
        fn dispose(&self) {
            while let Some(child) = self.obj().first_child() {
                child.unparent();
            }
        }
    }

    impl WidgetImpl for FillBin {
        fn measure(&self, orientation: gtk::Orientation, for_size: i32) -> (i32, i32, i32, i32) {
            let Some(child) = self.obj().first_child() else {
                return (0, 0, -1, -1);
            };
            let (min, nat, _, _) = child.measure(orientation, for_size);
            match orientation {
                gtk::Orientation::Vertical => (min, nat.max(100_000), -1, -1),
                _ => (min, nat, -1, -1),
            }
        }

        fn size_allocate(&self, width: i32, height: i32, baseline: i32) {
            if let Some(child) = self.obj().first_child() {
                child.allocate(width, height, baseline, None);
            }
        }
    }
}

glib::wrapper! {
    pub struct FillBin(ObjectSubclass<imp::FillBin>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl FillBin {
    pub fn new(child: &impl IsA<gtk::Widget>) -> Self {
        let bin: Self = glib::Object::new();
        child.set_parent(&bin);
        bin
    }
}
