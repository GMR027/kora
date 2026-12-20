//! Portadas: normalización de imágenes y diseños generados.
//!
//! Toda portada que entra en la biblioteca pasa por [`normalize`]: se valida
//! decodificándola, se endereza según su EXIF, se limita su tamaño y se guarda
//! como JPEG. Así un archivo roto nunca reemplaza a una portada buena y la
//! biblioteca no carga fotos de varios megas para pintar una miniatura.

use std::io::Cursor;

use base64::Engine;
use image::codecs::jpeg::JpegEncoder;
use image::{DynamicImage, ImageDecoder, ImageReader, Limits, Rgb, RgbImage};

use crate::error::{KoraError, Result};

const MAX_WIDTH: u32 = 1200;
const MAX_HEIGHT: u32 = 1800;
const THUMB_WIDTH: u32 = 280;
const THUMB_HEIGHT: u32 = 420;
const MAX_SOURCE_SIDE: u32 = 16_000;
const MAX_DECODE_BYTES: u64 = 512 * 1024 * 1024;
/// Un JPEG correcto por debajo de este peso se guarda tal cual, sin recomprimir.
const KEEP_JPEG_BYTES: usize = 700 * 1024;

/// Una imagen que el usuario puede elegir como portada.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CoverCandidate {
    /// Se devuelve tal cual a `library_set_cover`.
    pub id: String,
    /// `embedded`, `page` o `design`.
    pub kind: &'static str,
    pub position: usize,
    pub preview: String,
}

fn decode(bytes: &[u8]) -> Result<(DynamicImage, bool)> {
    let invalid = |error: &dyn std::fmt::Display| {
        KoraError::InvalidInput(format!("la imagen no se puede leer: {error}"))
    };
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|error| invalid(&error))?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_SOURCE_SIDE);
    limits.max_image_height = Some(MAX_SOURCE_SIDE);
    limits.max_alloc = Some(MAX_DECODE_BYTES);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().map_err(|error| invalid(&error))?;
    let orientation = decoder
        .orientation()
        .unwrap_or(image::metadata::Orientation::NoTransforms);
    let rotated = orientation != image::metadata::Orientation::NoTransforms;
    let mut image = DynamicImage::from_decoder(decoder).map_err(|error| invalid(&error))?;
    image.apply_orientation(orientation);
    Ok((image, rotated))
}

/// JPEG no tiene transparencia: se compone sobre blanco para que un PNG
/// recortado no acabe con el fondo negro.
fn flatten(image: DynamicImage) -> RgbImage {
    if !image.color().has_alpha() {
        return image.into_rgb8();
    }
    let source = image.into_rgba8();
    RgbImage::from_fn(source.width(), source.height(), |x, y| {
        let [r, g, b, a] = source.get_pixel(x, y).0;
        let mix =
            |channel: u8| ((channel as u32 * a as u32 + 255 * (255 - a as u32) + 127) / 255) as u8;
        Rgb([mix(r), mix(g), mix(b)])
    })
}

fn fit(image: DynamicImage, width: u32, height: u32) -> DynamicImage {
    if image.width() <= width && image.height() <= height {
        return image;
    }
    image.resize(width, height, image::imageops::FilterType::Triangle)
}

fn encode(image: DynamicImage, quality: u8) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    JpegEncoder::new_with_quality(&mut bytes, quality)
        .encode_image(&flatten(image))
        .map_err(|error| {
            KoraError::Internal(format!("no se pudo codificar la portada: {error}"))
        })?;
    Ok(bytes)
}

/// Valida y prepara una imagen para guardarla como portada en JPEG.
pub fn normalize(bytes: &[u8]) -> Result<Vec<u8>> {
    let (image, rotated) = decode(bytes)?;
    if image.width() < 16 || image.height() < 16 {
        return Err(KoraError::InvalidInput(
            "la imagen es demasiado pequeña para una portada".into(),
        ));
    }
    let is_jpeg = matches!(image::guess_format(bytes), Ok(image::ImageFormat::Jpeg));
    if is_jpeg
        && !rotated
        && bytes.len() <= KEEP_JPEG_BYTES
        && image.width() <= MAX_WIDTH
        && image.height() <= MAX_HEIGHT
    {
        return Ok(bytes.to_vec());
    }
    encode(fit(image, MAX_WIDTH, MAX_HEIGHT), 88)
}

/// Miniatura lista para un `<img>`, sin dejar archivos temporales.
pub fn preview(bytes: &[u8]) -> Result<String> {
    let (image, _) = decode(bytes)?;
    let jpeg = encode(fit(image, THUMB_WIDTH, THUMB_HEIGHT), 80)?;
    Ok(format!(
        "data:image/jpeg;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(jpeg)
    ))
}

/// Dimensiones sin decodificar los píxeles.
pub fn dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?
        .into_dimensions()
        .ok()
}

/// Decodifica una imagen enviada por la interfaz como `data:` URL.
pub fn from_data_url(value: &str) -> Result<Vec<u8>> {
    let (header, data) = value
        .split_once(',')
        .ok_or_else(|| KoraError::InvalidInput("la imagen recibida no es válida".into()))?;
    if !header.starts_with("data:image/") || !header.ends_with(";base64") {
        return Err(KoraError::InvalidInput(
            "la imagen recibida no es válida".into(),
        ));
    }
    base64::engine::general_purpose::STANDARD
        .decode(data)
        .map_err(|_| KoraError::InvalidInput("la imagen recibida no es válida".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(image: DynamicImage) -> Vec<u8> {
        let mut bytes = Vec::new();
        image
            .write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Png)
            .expect("png");
        bytes
    }

    #[test]
    fn shrinks_large_images_and_keeps_proportions() {
        let source = png(DynamicImage::new_rgb8(2400, 3000));
        let cover = normalize(&source).expect("portada");
        assert_eq!(&cover[..3], &[0xFF, 0xD8, 0xFF]);
        assert_eq!(dimensions(&cover), Some((1200, 1500)));
        // Volver a guardar la misma portada no la degrada ni cambia su hash.
        assert_eq!(normalize(&cover).expect("otra vez"), cover);
    }

    #[test]
    fn transparent_pixels_become_white() {
        let source = png(DynamicImage::new_rgba8(64, 96));
        let cover = normalize(&source).expect("portada");
        let pixel = image::load_from_memory(&cover).expect("jpeg").into_rgb8();
        assert!(pixel.get_pixel(30, 40).0.iter().all(|value| *value > 250));
    }

    #[test]
    fn rejects_files_that_are_not_images() {
        assert!(normalize(b"no es una imagen").is_err());
        assert!(normalize(&[0xFF, 0xD8, 0xFF, 0xE0, 0x00]).is_err());
        assert!(from_data_url("data:text/html;base64,AAAA").is_err());
        assert!(from_data_url("data:image/png;base64,%%%").is_err());
    }
}
