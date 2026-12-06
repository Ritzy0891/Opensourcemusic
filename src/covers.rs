//! Carátulas: la incrustada en el archivo o una imagen de la carpeta
//! (cover.jpg, folder.jpg…), reducida al tamaño en que se muestra.

use std::path::Path;

use gtk::{gdk, gdk_pixbuf, gio, glib};
use lofty::picture::PictureType;
use lofty::prelude::*;

const FOLDER_NAMES: &[&str] = &[
    "cover", "folder", "front", "album", "Cover", "Folder", "Front",
];
const FOLDER_EXTS: &[&str] = &["jpg", "jpeg", "png", "webp"];

/// Devuelve la carátula escalada para caber en `size`×`size` píxeles.
pub fn load(audio: &Path, size: i32) -> Option<gdk::Texture> {
    let data = embedded(audio).or_else(|| from_folder(audio))?;
    decode(data, size)
}

/// Decodifica una imagen y la reduce a `size`×`size` como máximo.
pub fn decode(data: Vec<u8>, size: i32) -> Option<gdk::Texture> {
    let stream = gio::MemoryInputStream::from_bytes(&glib::Bytes::from_owned(data));
    let pixbuf =
        gdk_pixbuf::Pixbuf::from_stream_at_scale(&stream, size, size, true, gio::Cancellable::NONE)
            .ok()?;
    #[allow(deprecated)]
    Some(gdk::Texture::for_pixbuf(&pixbuf))
}

fn embedded(audio: &Path) -> Option<Vec<u8>> {
    let options = lofty::config::ParseOptions::new().read_properties(false);
    let file = lofty::probe::Probe::open(audio)
        .and_then(|p| p.options(options).read())
        .ok()?;
    let pictures = file.tags().iter().flat_map(|t| t.pictures());
    let front = pictures
        .clone()
        .find(|p| p.pic_type() == PictureType::CoverFront);
    front
        .or_else(|| pictures.clone().next())
        .map(|p| p.data().to_vec())
}

fn from_folder(audio: &Path) -> Option<Vec<u8>> {
    // Imagen con el mismo nombre (p. ej. la miniatura que guarda yt-dlp).
    if let Some(data) = FOLDER_EXTS
        .iter()
        .find_map(|e| std::fs::read(audio.with_extension(e)).ok())
    {
        return Some(data);
    }
    let dir = audio.parent()?;
    FOLDER_NAMES
        .iter()
        .flat_map(|n| {
            FOLDER_EXTS
                .iter()
                .map(move |e| dir.join(format!("{n}.{e}")))
        })
        .find_map(|p| std::fs::read(p).ok())
}
