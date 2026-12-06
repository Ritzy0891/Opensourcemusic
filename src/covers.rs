//! Carátulas: la incrustada en el archivo o una imagen de la carpeta
//! (cover.jpg, folder.jpg…), reducida al tamaño en que se muestra.

use std::path::Path;

use gtk::gdk_pixbuf::prelude::*;
use gtk::prelude::*;
use gtk::{gdk, gdk_pixbuf};
use lofty::picture::PictureType;
use lofty::prelude::*;

const FOLDER_NAMES: &[&str] = &[
    "cover", "folder", "front", "album", "Cover", "Folder", "Front",
];
const FOLDER_EXTS: &[&str] = &["jpg", "jpeg", "png", "webp"];

/// Carátula cuadrada de `size` px (para la carátula grande).
pub fn load(audio: &Path, size: i32) -> Option<gdk::Texture> {
    let data = embedded(audio).or_else(|| from_folder(audio))?;
    decode(data, size)
}

/// Miniatura cuadrada de `size` px.
pub fn load_thumb(audio: &Path, size: i32) -> Option<gdk::Texture> {
    load(audio, size)
}

/// Decodifica una imagen y recorta el centro en un cuadrado de `size` px:
/// muchas carátulas de vídeo son 16:9 con franjas a los lados.
pub fn decode(data: Vec<u8>, size: i32) -> Option<gdk::Texture> {
    // Se decodifica directamente al tamaño final (lado corto = size), sin
    // pasar por la imagen completa: una carátula de 3000 px ocuparía 36 MB.
    let loader = gdk_pixbuf::PixbufLoader::new();
    loader.connect_size_prepared(move |l, w, h| {
        let short = w.min(h);
        if short > size {
            let scale = size as f64 / short as f64;
            l.set_size(
                ((w as f64 * scale).round() as i32).max(size),
                ((h as f64 * scale).round() as i32).max(size),
            );
        }
    });
    let ok = loader.write(&data).and_then(|_| loader.close());
    drop(data);
    if let Err(e) = ok {
        eprintln!("No se pudo leer una carátula: {e}");
        return None;
    }
    let pixbuf = loader.pixbuf()?;
    let (w, h) = (pixbuf.width(), pixbuf.height());
    let side = w.min(h);
    let square = pixbuf.new_subpixbuf((w - side) / 2, (h - side) / 2, side, side);
    let square = if side > size {
        square.scale_simple(size, size, gdk_pixbuf::InterpType::Bilinear)?
    } else {
        square.copy()?
    };
    #[allow(deprecated)]
    Some(gdk::Texture::for_pixbuf(&square))
}

/// Color medio de una miniatura (RGB 0–255), dando más peso a los píxeles
/// con color que a los grises, para que no salga un marrón apagado.
pub fn average_color(texture: &gdk::Texture) -> [f64; 3] {
    let (w, h) = (texture.width() as usize, texture.height() as usize);
    let stride = w * 4;
    let mut buf = vec![0u8; stride * h];
    // Formato por defecto de GDK: BGRA (premultiplicado) en memoria.
    texture.download(&mut buf, stride);
    weighted_average(&buf)
}

fn weighted_average(bgra: &[u8]) -> [f64; 3] {
    let mut sum = [0.0; 3];
    let mut total = 0.0;
    for px in bgra.chunks_exact(4) {
        let (b, g, r) = (px[0] as f64, px[1] as f64, px[2] as f64);
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let weight = (max - min) / 255.0 + 0.05;
        sum[0] += r * weight;
        sum[1] += g * weight;
        sum[2] += b * weight;
        total += weight;
    }
    if total == 0.0 {
        return [0.0; 3];
    }
    sum.map(|v| v / total)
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Diagnóstico con un archivo real:
    /// `COVER_FILE=/ruta/cancion.opus cargo test cover_of_file -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn cover_of_file() {
        let path = std::path::PathBuf::from(std::env::var("COVER_FILE").expect("COVER_FILE"));
        let data = embedded(&path);
        println!(
            "incrustada: {:?} bytes, cabecera {:02x?}",
            data.as_ref().map(Vec::len),
            data.as_ref().map(|d| &d[..d.len().min(12)])
        );
        let file = lofty::read_from_path(&path).expect("lofty");
        for tag in file.tags() {
            println!(
                "etiqueta {:?}: {} imágenes",
                tag.tag_type(),
                tag.pictures().len()
            );
        }
        let texture = data.and_then(|d| decode(d, 80));
        println!("textura: {:?}", texture.map(|t| (t.width(), t.height())));
        let thumb = load_thumb(&path, 40);
        println!("miniatura: {:?}", thumb.map(|t| (t.width(), t.height())));
    }

    #[test]
    fn decode_crops_wide_image_to_square() {
        let pixbuf =
            gdk_pixbuf::Pixbuf::new(gdk_pixbuf::Colorspace::Rgb, false, 8, 1600, 900).unwrap();
        let png = pixbuf.save_to_bufferv("png", &[]).unwrap();
        let t = decode(png, 120).expect("textura");
        assert_eq!((t.width(), t.height()), (120, 120));
        // Más pequeña que el tamaño pedido: no se agranda.
        let small = gdk_pixbuf::Pixbuf::new(gdk_pixbuf::Colorspace::Rgb, false, 8, 80, 50).unwrap();
        let t = decode(small.save_to_bufferv("png", &[]).unwrap(), 120).unwrap();
        assert_eq!((t.width(), t.height()), (50, 50));
    }

    #[test]
    fn colorful_pixels_win_over_grey() {
        // 1 píxel rojo y 3 grises: domina el rojo.
        let px = [
            0, 0, 255, 255, 128, 128, 128, 255, 128, 128, 128, 255, 128, 128, 128, 255,
        ];
        let [r, g, b] = weighted_average(&px);
        assert!(r > 200.0 && g < 60.0 && b < 60.0, "{r} {g} {b}");
    }
}
