use std::{io::Cursor, sync::Arc};

use image::{ImageFormat, Rgba, RgbaImage};
use memeforge::{
    files::{self, proportional_size},
    model::{Alignment, Caption, Document, Font, Format, Layer, Placement, Source},
    render::{self, layout},
};

fn caption(at: Placement, text: &str) -> Caption {
    Caption::new(at, text.to_owned())
}

fn test_image(width: u32, height: u32) -> RgbaImage {
    RgbaImage::from_fn(width, height, |x, y| {
        Rgba([
            (x * 37) as u8,
            (y * 51) as u8,
            ((x + y) * 11) as u8,
            (x * 9 + y * 3) as u8,
        ])
    })
}

fn document(pixels: RgbaImage, captions: Vec<Caption>) -> Document {
    let mut bytes = Cursor::new(Vec::new());
    pixels.write_to(&mut bytes, ImageFormat::Png).unwrap();
    let font = Font::fallback();
    Document {
        source: Arc::new(Source {
            name: "fixture.png".into(),
            pixels,
            bytes: Arc::from(bytes.into_inner()),
        }),
        layers: captions
            .into_iter()
            .enumerate()
            .map(|(index, caption)| Layer {
                id: index as u64 + 1,
                caption,
                font: font.clone(),
            })
            .collect(),
    }
}

#[test]
fn proportional_size_preserves_ratio_and_validates_limits() {
    assert_eq!(proportional_size([1920, 1080], 640).unwrap(), [640, 360]);
    assert_eq!(proportional_size([900, 1600], 450).unwrap(), [450, 800]);
    assert_eq!(proportional_size([1200, 1], 12).unwrap(), [12, 1]);
    assert!(proportional_size([1920, 1080], 0).is_err());
    assert!(proportional_size([1920, 1080], u32::MAX).is_err());
    assert!(proportional_size([1, 200], 16384).is_err());
}

#[test]
fn default_text_scales_with_the_source_but_uses_a_two_pixel_outline() {
    let font = Font::fallback();
    let face = rustybuzz::Face::from_slice(&font.data, 0).unwrap();
    assert!(face.glyph_index('Ё').is_some());
    let caption = caption(Placement::Top, "Привет, мир!");
    let small = layout(&caption, &face, [640, 480]).unwrap();
    let large = layout(&caption, &face, [1280, 960]).unwrap();
    assert!((large.font_px - small.font_px * 2.0).abs() < 0.01);
    assert_eq!(small.outline_px, 2.0);
    assert_eq!(large.outline_px, 2.0);
    assert_eq!(small.lines, ["ПРИВЕТ, МИР!"]);
}

#[test]
fn wraps_words_and_graphemes_and_reduces_text_to_fit() {
    let font = Font::fallback();
    let face = rustybuzz::Face::from_slice(&font.data, 0).unwrap();
    let mut caption = caption(
        Placement::Top,
        &format!("первая строка\n{} 🧪", "дли́нноеслово".repeat(18)),
    );
    caption.uppercase = false;
    caption.size = 0.85;
    let shown = layout(&caption, &face, [330, 620]).unwrap();
    assert!(shown.font_px < 330.0 * 0.85);
    assert!(shown.lines.len() > 2);
    assert!(shown.lines.iter().all(|line| !line.starts_with('\u{301}')));
    assert_eq!(
        shown
            .lines
            .concat()
            .split_whitespace()
            .collect::<String>()
            .to_lowercase(),
        caption
            .text
            .split_whitespace()
            .collect::<String>()
            .to_lowercase(),
    );
}

#[test]
fn pins_positions_and_keeps_stroked_text_inside_unusual_canvases() {
    let font = Font::fallback();
    let face = rustybuzz::Face::from_slice(&font.data, 0).unwrap();
    for size in [[320, 1000], [1000, 260], [8, 70]] {
        let mut caption = caption(Placement::Top, "Первая строка\nЙ за ней");
        caption.position = [0.0, 0.0];
        caption.outline_px = 15.0;
        caption.auto_size = false;
        caption.size = 0.85;
        let first = layout(&caption, &face, size).unwrap();
        caption.position = [1.0, 1.0];
        let last = layout(&caption, &face, size).unwrap();
        assert!(first.bounds.left >= 0.0 && first.bounds.top >= 0.0);
        assert!(last.bounds.left + last.bounds.width <= size[0] as f32 + 0.01);
        assert!(last.bounds.top + last.bounds.height <= size[1] as f32 + 0.01);
        assert!(last.bounds.top >= first.bounds.top);
    }
}

#[test]
fn preview_and_export_share_source_coordinates_and_real_strokes() {
    let mut caption = caption(Placement::Bottom, "TEST\nЮ");
    caption.alignment = Alignment::Right;
    caption.outline_px = 6.0;
    let document = document(
        RgbaImage::from_pixel(600, 400, Rgba([0, 0, 0, 0])),
        vec![caption],
    );
    let preview = render::render(&document, [300, 200]).unwrap();
    let output_overlay = render::render(&document, [600, 400]).unwrap();
    assert_eq!(
        preview.layouts[0].1.bounds.width,
        output_overlay.layouts[0].1.bounds.width
    );
    assert_eq!(
        preview.layouts[0].1.bounds.top,
        output_overlay.layouts[0].1.bounds.top
    );
    let output = files::export_pixels(&document, [600, 400]).unwrap();
    assert!(output.pixels().any(|pixel| pixel.0 == [0, 0, 0, 255]));
    assert!(output.pixels().any(|pixel| pixel.0 == [255; 4]));
    assert!(output.pixels().any(|pixel| (1..255).contains(&pixel[3])));
    assert_eq!(output.get_pixel(0, 0).0, [0; 4]);
}

#[test]
fn codecs_export_and_reopen_images() {
    let input = test_image(64, 48);
    for (format, image_format) in [
        (Format::Png, ImageFormat::Png),
        (Format::Jpeg, ImageFormat::Jpeg),
        (Format::WebP, ImageFormat::WebP),
    ] {
        let mut bytes = Vec::new();
        files::encode(&input, &mut bytes, format, 82, true).unwrap();
        let image = image::load_from_memory_with_format(&bytes, image_format)
            .unwrap()
            .into_rgba8();
        assert_eq!(image.dimensions(), (64, 48));
        if format == Format::Jpeg {
            assert!(image.pixels().all(|pixel| pixel[3] == 255));
        } else {
            for (original, decoded) in input.pixels().zip(image.pixels()) {
                if format == Format::Png || original[3] != 0 {
                    assert_eq!(decoded, original);
                } else {
                    assert_eq!(decoded[3], 0);
                }
            }
        }
    }
    for format in [Format::Jpeg, Format::WebP] {
        let mut low = Vec::new();
        let mut high = Vec::new();
        files::encode(&input, &mut low, format, 20, false).unwrap();
        files::encode(&input, &mut high, format, 96, false).unwrap();
        assert_ne!(low, high);
    }
}

#[test]
fn editable_project_round_trips_source_and_styles() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("meme.memeforge");
    let mut second = caption(Placement::Bottom, "Второй слой");
    second.position = [0.62, 0.82];
    second.color = [90, 110, 150, 220];
    let document = document(
        test_image(160, 90),
        vec![caption(Placement::Top, "First"), second],
    );
    files::save_project(&path, &document).unwrap();
    let reopened = files::open_project(&path).unwrap();
    assert!(reopened.unavailable_fonts.is_empty());
    assert_eq!(
        reopened.document.layers[1].caption,
        document.layers[1].caption
    );
    assert_eq!(
        reopened.document.layers[0].font.data,
        document.layers[0].font.data
    );
    assert_eq!(reopened.document.source.bytes, document.source.bytes);
    assert_eq!(
        files::export_pixels(&reopened.document, [160, 90]).unwrap(),
        files::export_pixels(&document, [160, 90]).unwrap()
    );
    let bytes = std::fs::read(&path).unwrap();
    std::fs::write(&path, &bytes[..bytes.len() - 3]).unwrap();
    assert!(files::open_project(&path).is_err());
}

#[test]
fn legacy_clime_project_opens_with_its_layers_and_image() {
    let dir = tempfile::tempdir().unwrap();
    let current = dir.path().join("meme.memeforge");
    let legacy = dir.path().join("meme.clime");
    let original = document(
        test_image(64, 48),
        vec![caption(Placement::Top, "Старая надпись")],
    );
    files::save_project(&current, &original).unwrap();
    let mut bytes = std::fs::read(current).unwrap();
    let legacy_header = b"CAPTIONLIME\x01";
    assert!(bytes.starts_with(b"MEMEFORGE\0\0\x01"));
    bytes[..legacy_header.len()].copy_from_slice(legacy_header);
    std::fs::write(&legacy, bytes).unwrap();

    let opened = files::open_project(&legacy).unwrap().document;
    assert_eq!(opened.source.bytes, original.source.bytes);
    assert_eq!(opened.layers[0].caption, original.layers[0].caption);
}

#[test]
fn protected_font_data_is_not_written_into_projects() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("meme.memeforge");
    let mut document = document(
        test_image(64, 48),
        vec![caption(Placement::Top, "Protected")],
    );
    document.layers[0].font.name = "Impact".into();
    files::save_project(&path, &document).unwrap();
    let contents = std::fs::read(&path).unwrap();
    let font = &document.layers[0].font;
    assert!(contents.len() < font.data.len());
    assert!(contents.windows(6).any(|window| window == b"Impact"));
}

#[test]
fn invalid_inputs_and_failed_writes_do_not_replace_existing_files() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("bad.webp");
    std::fs::write(&path, b"incomplete image").unwrap();
    assert!(files::open_image(&path).is_err());
    assert!(files::open_font(&path).is_err());
    assert!(
        files::atomic_write(&path, |writer| {
            std::io::Write::write_all(writer, b"can never be published")?;
            anyhow::bail!("operation failed");
        })
        .is_err()
    );
    assert_eq!(std::fs::read(&path).unwrap(), b"incomplete image");
}
