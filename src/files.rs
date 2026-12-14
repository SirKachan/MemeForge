use crate::language::tr;
use crate::trf;
use std::{
    borrow::Cow,
    fs::{self, File},
    io::{BufReader, BufWriter, Cursor, Read, Write},
    path::Path,
    sync::Arc,
};

use anyhow::{Context, Result, bail, ensure};
use image::{
    DynamicImage, ExtendedColorType, ImageDecoder, ImageEncoder, ImageFormat, ImageReader, Limits,
    RgbaImage,
    codecs::{jpeg::JpegEncoder, png::PngEncoder},
    imageops::FilterType,
};
use serde::{Deserialize, Serialize};

use crate::{
    model::{
        Caption, Document, Font, Format, Layer, MAX_CAPTIONS, MAX_FONT_BYTES, MAX_IMAGE_BYTES,
        Settings, Source,
    },
    render,
};

pub const MAX_EDGE: u32 = 16384;
pub const MAX_PIXELS: u64 = 48_000_000;
pub const PREVIEW_EDGE: u32 = 1400;
pub const PROJECT_EXTENSION: &str = "memeforge";
pub const LEGACY_PROJECT_EXTENSION: &str = "clime";
const PROJECT_MAGIC: &[u8; 12] = b"MEMEFORGE\0\0\x01";
const LEGACY_PROJECT_MAGIC: &[u8; 12] = b"CAPTIONLIME\x01";
const MAX_MANIFEST: usize = 2 * 1024 * 1024;
const MAX_PROJECT_BYTES: u64 = 384 * 1024 * 1024;

fn read_file(path: &Path, max: u64) -> Result<Vec<u8>> {
    let file = File::open(path).with_context(|| {
        trf!(
            "Не удалось открыть «{}»",
            "Could not open “{}”",
            path.display()
        )
    })?;
    let mut bytes = Vec::new();
    file.take(max + 1).read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() as u64 <= max,
        tr(
            "Файл превышает допустимый размер",
            "File exceeds the size limit"
        )
    );
    Ok(bytes)
}

pub fn validate_dimensions(width: u32, height: u32) -> Result<()> {
    ensure!(
        width > 0
            && height > 0
            && width <= MAX_EDGE
            && height <= MAX_EDGE
            && u64::from(width) * u64::from(height) <= MAX_PIXELS,
        trf!(
            "Изображение должно иметь до {MAX_EDGE} пикселей по стороне и до 48 мегапикселей",
            "Images must be at most {MAX_EDGE} pixels per side and 48 megapixels in total"
        )
    );
    Ok(())
}

pub fn proportional_size(original: [u32; 2], width: u32) -> Result<[u32; 2]> {
    validate_dimensions(original[0], original[1])?;
    let height = ((u64::from(width) * u64::from(original[1]) + u64::from(original[0]) / 2)
        / u64::from(original[0]))
    .clamp(1, u64::from(u32::MAX)) as u32;
    validate_dimensions(width, height)?;
    Ok([width, height])
}

pub fn scaled_size([width, height]: [u32; 2], limit: u32) -> [u32; 2] {
    let longest = width.max(height);
    if longest <= limit {
        return [width, height];
    }
    let scale = |side| {
        ((u64::from(side) * u64::from(limit) + u64::from(longest) / 2) / u64::from(longest)).max(1)
            as u32
    };
    [scale(width), scale(height)]
}

fn decode(name: String, bytes: Arc<[u8]>) -> Result<Source> {
    let format = image::guess_format(&bytes).context(tr(
        "Поддерживаются PNG, JPEG и WebP",
        "Supported formats are PNG, JPEG and WebP",
    ))?;
    ensure!(
        matches!(
            format,
            ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP
        ),
        tr(
            "Поддерживаются PNG, JPEG и WebP",
            "Supported formats are PNG, JPEG and WebP"
        )
    );
    let mut reader = ImageReader::with_format(Cursor::new(&bytes), format);
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_EDGE);
    limits.max_image_height = Some(MAX_EDGE);
    limits.max_alloc = Some(MAX_IMAGE_BYTES);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().context(tr(
        "Не удалось прочитать изображение",
        "Could not read the image",
    ))?;
    let (width, height) = decoder.dimensions();
    validate_dimensions(width, height)?;
    let orientation = decoder.orientation().context(tr(
        "Не удалось прочитать ориентацию изображения",
        "Could not read image orientation",
    ))?;
    let mut image = DynamicImage::from_decoder(decoder)
        .context(tr("Изображение повреждено", "Image is corrupted"))?;
    image.apply_orientation(orientation);
    Ok(Source {
        name,
        pixels: image.into_rgba8(),
        bytes,
    })
}

pub fn open_image(path: &Path) -> Result<Source> {
    decode(
        path.file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        Arc::from(read_file(path, MAX_IMAGE_BYTES)?),
    )
}

pub fn clipboard_source() -> Result<Source> {
    let mut clipboard = arboard::Clipboard::new()
        .context(tr("Буфер обмена недоступен", "Clipboard unavailable"))?;
    let data = clipboard.get_image().context(tr(
        "В буфере обмена нет изображения",
        "No image on the clipboard",
    ))?;
    let width = u32::try_from(data.width)
        .context(tr("Слишком широкое изображение", "Image is too wide"))?;
    let height = u32::try_from(data.height)
        .context(tr("Слишком высокое изображение", "Image is too tall"))?;
    validate_dimensions(width, height)?;
    let pixels = RgbaImage::from_raw(width, height, data.bytes.into_owned()).context(tr(
        "Некорректное изображение в буфере обмена",
        "Invalid clipboard image",
    ))?;
    let mut bytes = Vec::new();
    PngEncoder::new(&mut bytes).write_image(
        pixels.as_raw(),
        width,
        height,
        ExtendedColorType::Rgba8,
    )?;
    Ok(Source {
        name: tr("Из буфера обмена", "From clipboard").into(),
        pixels,
        bytes: Arc::from(bytes),
    })
}

pub fn open_font(path: &Path) -> Result<Font> {
    Font::from_bytes(Arc::from(read_file(path, MAX_FONT_BYTES)?), 0)
}

pub fn resized(source: &RgbaImage, [width, height]: [u32; 2]) -> RgbaImage {
    image::imageops::resize(source, width, height, FilterType::Lanczos3)
}

pub fn export_pixels(document: &Document, size: [u32; 2]) -> Result<RgbaImage> {
    validate_dimensions(size[0], size[1])?;
    let mut pixels = if size == document.dimensions() {
        document.source.pixels.clone()
    } else {
        resized(&document.source.pixels, size)
    };
    let overlay = render::render(document, size)?;
    render::composite(&mut pixels, &overlay.pixmap);
    Ok(pixels)
}

pub fn encode(
    pixels: &RgbaImage,
    output: &mut impl Write,
    format: Format,
    quality: u8,
    lossless_webp: bool,
) -> Result<()> {
    let (width, height) = pixels.dimensions();
    match format {
        Format::Png => PngEncoder::new(output).write_image(
            pixels.as_raw(),
            width,
            height,
            ExtendedColorType::Rgba8,
        )?,
        Format::Jpeg => {
            let rgb = pixels
                .pixels()
                .flat_map(|pixel| {
                    [0, 1, 2].map(|channel| {
                        let alpha = u16::from(pixel[3]);
                        ((u16::from(pixel[channel]) * alpha + 255 * (255 - alpha) + 127) / 255)
                            as u8
                    })
                })
                .collect::<Vec<_>>();
            JpegEncoder::new_with_quality(output, quality.clamp(1, 100)).encode(
                &rgb,
                width,
                height,
                ExtendedColorType::Rgb8,
            )?;
        }
        Format::WebP => {
            ensure!(
                width <= 16383 && height <= 16383,
                tr(
                    "WebP допускает до 16 383 пикселей по стороне",
                    "WebP supports up to 16,383 pixels per side"
                )
            );
            let encoder = webp::Encoder::from_rgba(pixels.as_raw(), width, height);
            let bytes = encoder
                .encode_simple(lossless_webp, f32::from(quality.clamp(1, 100)))
                .map_err(|error| {
                    anyhow::Error::msg(trf!(
                        "Ошибка кодирования WebP: {error:?}",
                        "WebP encoding failed: {error:?}"
                    ))
                })?;
            output.write_all(&bytes)?;
        }
    }
    Ok(())
}

pub fn atomic_write(
    path: &Path,
    action: impl FnOnce(&mut BufWriter<&mut File>) -> Result<()>,
) -> Result<()> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut file = tempfile::NamedTempFile::new_in(parent).context(tr(
        "Не удалось создать временный файл",
        "Could not create a temporary file",
    ))?;
    {
        let mut writer = BufWriter::new(file.as_file_mut());
        action(&mut writer)?;
        writer.flush()?;
    }
    file.as_file().sync_all()?;
    file.persist(path).with_context(|| {
        trf!(
            "Не удалось сохранить «{}»",
            "Could not save “{}”",
            path.display()
        )
    })?;
    Ok(())
}

pub fn copy_image(clipboard: &mut arboard::Clipboard, pixels: RgbaImage) -> Result<()> {
    let data = arboard::ImageData {
        width: pixels.width() as usize,
        height: pixels.height() as usize,
        bytes: Cow::Owned(pixels.into_raw()),
    };
    clipboard.set_image(data).context(tr(
        "Не удалось скопировать изображение",
        "Could not copy image",
    ))
}

#[derive(Serialize, Deserialize)]
struct Manifest {
    name: String,
    image_bytes: u64,
    fonts: Vec<StoredFont>,
    layers: Vec<StoredLayer>,
}

#[derive(Serialize, Deserialize)]
enum StoredFont {
    Embedded { bytes: u64, index: u32 },
    Local { family: String },
}

impl StoredFont {
    fn bytes(&self) -> u64 {
        match self {
            Self::Embedded { bytes, .. } => *bytes,
            Self::Local { .. } => 0,
        }
    }
}

#[derive(Serialize, Deserialize)]
struct StoredLayer {
    caption: Caption,
    font: usize,
}

pub fn save_project(path: &Path, document: &Document) -> Result<()> {
    let mut fonts = Vec::<&Font>::new();
    let mut layers = Vec::new();
    for layer in &document.layers {
        let font = fonts
            .iter()
            .position(|font| *font == &layer.font)
            .unwrap_or_else(|| {
                fonts.push(&layer.font);
                fonts.len() - 1
            });
        layers.push(StoredLayer {
            caption: layer.caption.clone(),
            font,
        });
    }
    let image_bytes = document.source.bytes.len() as u64;
    let manifest = Manifest {
        name: document.source.name.clone(),
        image_bytes,
        layers,
        fonts: fonts
            .iter()
            .map(|font| {
                if font.may_embed() {
                    StoredFont::Embedded {
                        bytes: font.data.len() as u64,
                        index: font.index,
                    }
                } else {
                    StoredFont::Local {
                        family: font.name.clone(),
                    }
                }
            })
            .collect(),
    };
    let header = serde_json::to_vec(&manifest)?;
    let total = PROJECT_MAGIC.len() as u64
        + 4
        + header.len() as u64
        + image_bytes
        + manifest.fonts.iter().map(StoredFont::bytes).sum::<u64>();
    ensure!(
        header.len() <= MAX_MANIFEST && total <= MAX_PROJECT_BYTES,
        tr("Файл проекта слишком большой", "Project file is too large")
    );
    atomic_write(path, |out| {
        out.write_all(PROJECT_MAGIC)?;
        out.write_all(&(header.len() as u32).to_le_bytes())?;
        out.write_all(&header)?;
        out.write_all(&document.source.bytes)?;
        for (font, stored) in fonts.iter().zip(&manifest.fonts) {
            if matches!(stored, StoredFont::Embedded { .. }) {
                out.write_all(&font.data)?;
            }
        }
        Ok(())
    })
}

pub struct OpenedProject {
    pub document: Document,
    pub unavailable_fonts: Vec<String>,
}

pub fn open_project(path: &Path) -> Result<OpenedProject> {
    let file =
        File::open(path).context(tr("Не удалось открыть проект", "Could not open project"))?;
    let length = file.metadata()?.len();
    ensure!(
        length <= MAX_PROJECT_BYTES,
        tr("Файл проекта слишком большой", "Project file is too large")
    );
    let mut reader = BufReader::new(file);
    let mut magic = [0; PROJECT_MAGIC.len()];
    reader.read_exact(&mut magic)?;
    ensure!(
        &magic == PROJECT_MAGIC || &magic == LEGACY_PROJECT_MAGIC,
        tr(
            "Неподдерживаемая версия или формат проекта",
            "Unsupported project version or format"
        )
    );
    let mut header_len = [0u8; 4];
    reader.read_exact(&mut header_len)?;
    let header_len = u32::from_le_bytes(header_len) as usize;
    ensure!(
        header_len <= MAX_MANIFEST,
        tr(
            "Заголовок проекта слишком большой",
            "Project header is too large"
        )
    );
    let mut header = vec![0; header_len];
    reader.read_exact(&mut header)?;
    let manifest: Manifest = serde_json::from_slice(&header).context(tr(
        "Параметры проекта повреждены",
        "Project settings are corrupted",
    ))?;
    ensure!(
        manifest.image_bytes <= MAX_IMAGE_BYTES,
        tr(
            "Изображение проекта слишком большое",
            "Project image is too large"
        )
    );
    ensure!(
        manifest.fonts.len() <= MAX_CAPTIONS && manifest.layers.len() <= MAX_CAPTIONS,
        tr(
            "Слишком много слоёв в проекте",
            "Too many layers in the project"
        )
    );
    let mut expected = PROJECT_MAGIC.len() as u64 + 4 + header_len as u64 + manifest.image_bytes;
    for font in &manifest.fonts {
        ensure!(
            font.bytes() <= MAX_FONT_BYTES,
            tr("Шрифт проекта слишком большой", "Project font is too large")
        );
        expected += font.bytes();
    }
    ensure!(
        expected == length,
        tr(
            "Размер данных проекта не совпадает с заголовком",
            "Project data size does not match the header"
        )
    );
    let mut image = vec![0; manifest.image_bytes as usize];
    reader.read_exact(&mut image)?;
    let source = Arc::new(decode(manifest.name, Arc::from(image))?);
    let mut fonts = Vec::new();
    let mut database = None;
    let mut unavailable_fonts = Vec::new();
    for stored in manifest.fonts {
        let font = match stored {
            StoredFont::Embedded { bytes, index } => {
                let mut data = vec![0; bytes as usize];
                reader.read_exact(&mut data)?;
                Font::from_bytes(Arc::from(data), index)?
            }
            StoredFont::Local { family } => {
                let database = database.get_or_insert_with(|| {
                    let mut database = fontdb::Database::new();
                    database.load_system_fonts();
                    database
                });
                Font::find_system(database, &family).unwrap_or_else(|| {
                    unavailable_fonts.push(family);
                    Font::fallback()
                })
            }
        };
        fonts.push(font);
    }
    let mut layers = Vec::new();
    for (index, layer) in manifest.layers.into_iter().enumerate() {
        layer.caption.validate()?;
        let Some(font) = fonts.get(layer.font) else {
            bail!(tr(
                "В проекте отсутствует один из шрифтов",
                "A project font is missing"
            ))
        };
        layers.push(Layer {
            id: index as u64 + 1,
            caption: layer.caption,
            font: font.clone(),
        });
    }
    Ok(OpenedProject {
        document: Document { source, layers },
        unavailable_fonts,
    })
}

fn settings_path(app_name: &str) -> Option<std::path::PathBuf> {
    directories::ProjectDirs::from("", "", app_name)
        .map(|paths| paths.config_dir().join("settings.json"))
}

pub fn read_settings() -> Settings {
    let Some(path) = settings_path("MemeForge") else {
        return Settings::default();
    };
    let path = if path.exists() {
        path
    } else {
        settings_path("Captionlime").unwrap_or(path)
    };
    let mut settings: Settings = read_file(&path, 64 * 1024)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    settings.zoom = settings.zoom.clamp(0.25, 4.0);
    settings.quality = settings.quality.clamp(1, 100);
    settings
}

pub fn write_settings(settings: &Settings) -> Result<()> {
    let path = settings_path("MemeForge").context(tr(
        "Каталог настроек недоступен",
        "Settings directory unavailable",
    ))?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    atomic_write(&path, |output| {
        serde_json::to_writer_pretty(output, settings)?;
        Ok(())
    })
}
