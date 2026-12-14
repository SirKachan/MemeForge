use crate::language::tr;
use std::{path::PathBuf, sync::Arc};

use anyhow::{Context, Result, ensure};
use image::RgbaImage;
use serde::{Deserialize, Serialize};

pub const MAX_CAPTIONS: usize = 64;
pub const MAX_TEXT_BYTES: usize = 4096;
pub const MAX_FONT_BYTES: u64 = 32 * 1024 * 1024;
pub const MAX_IMAGE_BYTES: u64 = 256 * 1024 * 1024;

#[derive(Clone, Debug)]
pub struct Font {
    pub name: String,
    pub data: Arc<[u8]>,
    pub index: u32,
}

impl PartialEq for Font {
    fn eq(&self, other: &Self) -> bool {
        self.index == other.index && Arc::ptr_eq(&self.data, &other.data)
    }
}

impl Font {
    pub fn from_bytes(data: Arc<[u8]>, index: u32) -> Result<Self> {
        ensure!(
            data.len() as u64 <= MAX_FONT_BYTES,
            tr("Файл шрифта слишком большой", "Font file is too large")
        );
        let face = rustybuzz::ttf_parser::Face::parse(&data, index).context(tr(
            "Файл шрифта повреждён или имеет неподдерживаемый формат",
            "Font file is damaged or unsupported",
        ))?;
        ensure!(
            face.tables().glyf.is_some()
                || face.tables().cff.is_some()
                || face.tables().cff2.is_some(),
            tr(
                "У шрифта отсутствуют векторные контуры",
                "Font has no vector outlines"
            )
        );
        use rustybuzz::ttf_parser::name_id;
        let name = [name_id::TYPOGRAPHIC_FAMILY, name_id::FAMILY]
            .into_iter()
            .find_map(|id| {
                face.names()
                    .into_iter()
                    .filter(|n| n.name_id == id)
                    .find_map(|n| n.to_string())
            })
            .unwrap_or_else(|| tr("Пользовательский шрифт", "Custom font").into());
        Ok(Self { name, data, index })
    }

    pub fn fallback() -> Self {
        Self {
            name: "Roboto Condensed Black".into(),
            data: Arc::from(&include_bytes!("../assets/RobotoCondensed-Black.ttf")[..]),
            index: 0,
        }
    }

    pub fn may_embed(&self) -> bool {
        use rustybuzz::ttf_parser::Permissions;
        !self.name.eq_ignore_ascii_case("Impact")
            && rustybuzz::ttf_parser::Face::parse(&self.data, self.index).is_ok_and(|face| {
                face.is_outline_embedding_allowed()
                    && matches!(
                        face.permissions(),
                        Some(Permissions::Installable | Permissions::Editable)
                    )
            })
    }

    pub fn find_system(database: &fontdb::Database, family: &str) -> Option<Self> {
        let face = database.faces().find(|face| {
            face.families
                .iter()
                .any(|(name, _)| name.eq_ignore_ascii_case(family))
        })?;
        database
            .with_face_data(face.id, |bytes, index| {
                if bytes.len() as u64 > MAX_FONT_BYTES {
                    return None;
                }
                Self::from_bytes(Arc::from(bytes), index).ok()
            })
            .flatten()
    }

    pub fn system_default() -> Self {
        let mut database = fontdb::Database::new();
        database.load_system_fonts();
        Self::find_system(&database, "Impact").unwrap_or_else(Self::fallback)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Alignment {
    Left,
    #[default]
    Center,
    Right,
}

#[derive(Clone, Copy, Debug)]
pub enum Placement {
    Top,
    Middle,
    Bottom,
}

impl Placement {
    pub fn y(self) -> f32 {
        match self {
            Self::Top => 0.095,
            Self::Middle => 0.5,
            Self::Bottom => 0.905,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Caption {
    pub text: String,
    pub position: [f32; 2],
    pub size: f32,
    pub auto_size: bool,
    pub uppercase: bool,
    pub color: [u8; 4],
    pub outline: [u8; 4],
    pub outline_px: f32,
    pub alignment: Alignment,
}

impl Caption {
    pub fn new(placement: Placement, text: String) -> Self {
        Self {
            text,
            position: [0.5, placement.y()],
            size: 0.108,
            auto_size: true,
            uppercase: true,
            color: [255; 4],
            outline: [0, 0, 0, 255],
            outline_px: 2.0,
            alignment: Alignment::Center,
        }
    }

    pub fn reset_style(&mut self) {
        let mut defaults = Self::new(Placement::Middle, std::mem::take(&mut self.text));
        defaults.position = self.position;
        *self = defaults;
    }

    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.text.len() <= MAX_TEXT_BYTES,
            tr("Слишком длинная надпись", "Caption is too long")
        );
        ensure!(
            self.position.iter().all(|p| (0.0..=1.0).contains(p)),
            tr("Некорректная позиция надписи", "Invalid caption position")
        );
        ensure!(
            (0.005..=1.0).contains(&self.size),
            tr("Некорректный размер текста", "Invalid text size")
        );
        ensure!(
            (0.0..=100.0).contains(&self.outline_px),
            tr("Некорректная толщина обводки", "Invalid outline width")
        );
        Ok(())
    }
}

#[derive(Debug)]
pub struct Source {
    pub name: String,
    pub pixels: RgbaImage,
    pub bytes: Arc<[u8]>,
}

#[derive(Clone, Debug)]
pub struct Layer {
    pub id: u64,
    pub caption: Caption,
    pub font: Font,
}

#[derive(Clone, Debug)]
pub struct Document {
    pub source: Arc<Source>,
    pub layers: Vec<Layer>,
}

impl Document {
    pub fn layer(&self, id: u64) -> Option<&Layer> {
        self.layers.iter().find(|layer| layer.id == id)
    }

    pub fn layer_mut(&mut self, id: u64) -> Option<&mut Layer> {
        self.layers.iter_mut().find(|layer| layer.id == id)
    }

    pub fn dimensions(&self) -> [u32; 2] {
        [self.source.pixels.width(), self.source.pixels.height()]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Format {
    Png,
    Jpeg,
    WebP,
}

impl Format {
    pub const ALL: [Self; 3] = [Self::Png, Self::Jpeg, Self::WebP];

    pub fn label(self) -> &'static str {
        match self {
            Self::Png => "PNG",
            Self::Jpeg => "JPEG",
            Self::WebP => "WebP",
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpg",
            Self::WebP => "webp",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub language: crate::language::Language,
    pub format: Format,
    pub quality: u8,
    pub lossless_webp: bool,
    pub zoom: f32,
    pub last_font: Option<PathBuf>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: Default::default(),
            format: Format::Png,
            quality: 92,
            lossless_webp: true,
            zoom: 1.0,
            last_font: None,
        }
    }
}
