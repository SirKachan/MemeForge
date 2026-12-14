use crate::language::tr;
use anyhow::{Context, Result};
use image::RgbaImage;
use rustybuzz::{
    Face, GlyphBuffer, UnicodeBuffer,
    ttf_parser::{GlyphId, OutlineBuilder},
};
use tiny_skia::{FillRule, LineJoin, Paint, PathBuilder, Pixmap, Stroke, Transform};
use unicode_linebreak::{BreakOpportunity, linebreaks};
use unicode_segmentation::UnicodeSegmentation;

use crate::model::{Alignment, Caption, Document};

#[derive(Clone, Copy, Debug, Default)]
pub struct Bounds {
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Clone, Debug)]
pub struct CaptionLayout {
    pub bounds: Bounds,
    pub font_px: f32,
    pub outline_px: f32,
    pub lines: Vec<String>,
    positioned: Vec<(GlyphId, f32, f32)>,
}

struct ShapedLine {
    glyphs: Vec<(GlyphId, f32, f32)>,
    left: f32,
    right: f32,
    top: Option<f32>,
    bottom: Option<f32>,
}

fn shape(face: &Face<'_>, text: &str) -> GlyphBuffer {
    let mut buffer = UnicodeBuffer::new();
    buffer.push_str(text);
    buffer.guess_segment_properties();
    rustybuzz::shape(face, &[], buffer)
}

fn shaped_line(face: &Face<'_>, text: &str) -> ShapedLine {
    let buffer = shape(face, text);
    let mut line = ShapedLine {
        glyphs: Vec::new(),
        left: 0.0,
        right: 0.0,
        top: None,
        bottom: None,
    };
    let mut advance = 0.0;
    for (glyph, position) in buffer.glyph_infos().iter().zip(buffer.glyph_positions()) {
        let id = GlyphId(glyph.glyph_id as u16);
        let x = advance + position.x_offset as f32;
        let y = -(position.y_offset as f32);
        if let Some(rect) = face.glyph_bounding_box(id) {
            line.left = line.left.min(x + f32::from(rect.x_min));
            line.right = line.right.max(x + f32::from(rect.x_max));
            let top = y - f32::from(rect.y_max);
            let bottom = y - f32::from(rect.y_min);
            line.top = Some(line.top.map_or(top, |ink| ink.min(top)));
            line.bottom = Some(line.bottom.map_or(bottom, |ink| ink.max(bottom)));
            line.glyphs.push((id, x, y));
        }
        advance += position.x_advance as f32;
    }
    line.right = line.right.max(advance);
    line
}

fn text_width(face: &Face<'_>, text: &str) -> f32 {
    let shaped = shaped_line(face, text.trim_end());
    shaped.right - shaped.left
}

fn wrap(face: &Face<'_>, text: &str, width: f32, max_lines: usize) -> Option<Vec<String>> {
    let mut lines = Vec::new();
    for paragraph in text.split('\n') {
        let paragraph = paragraph.trim_end_matches('\r');
        let mut start = 0;
        let mut end = 0;
        let mut estimated_width = 0.0;
        let space_width = face
            .glyph_index(' ')
            .and_then(|id| face.glyph_hor_advance(id))
            .map_or(0.0, f32::from);
        for (next, opportunity) in linebreaks(paragraph) {
            let item = &paragraph[end..next];
            let item_trimmed = item.trim_end();
            let item_width = text_width(face, item_trimmed);
            let space_after = item[item_trimmed.len()..].chars().count() as f32 * space_width;
            if start < end
                && estimated_width + item_width > width
                && text_width(face, paragraph[start..next].trim_start()) > width
            {
                lines.push(paragraph[start..end].trim().to_owned());
                start = end;
                estimated_width = 0.0;
            }
            if item_width > width {
                let mut piece = end;
                let mut current = end;
                for (offset, cluster) in item.grapheme_indices(true) {
                    let boundary = end + offset + cluster.len();
                    if current > piece && text_width(face, &paragraph[piece..boundary]) > width {
                        lines.push(paragraph[piece..current].trim().to_owned());
                        piece = current;
                        if lines.len() >= max_lines {
                            return None;
                        }
                    }
                    current = boundary;
                }
                start = piece;
                estimated_width = text_width(face, &paragraph[start..next]);
            } else {
                estimated_width += item_width + space_after;
            }
            end = next;
            if opportunity == BreakOpportunity::Mandatory && end < paragraph.len() {
                lines.push(paragraph[start..end].trim().to_owned());
                start = end;
                estimated_width = 0.0;
            }
            if lines.len() >= max_lines {
                return None;
            }
        }
        lines.push(paragraph[start..].trim().to_owned());
        if lines.len() > max_lines {
            return None;
        }
    }
    Some(lines)
}

struct Block {
    scale: f32,
    width: f32,
    top: f32,
    height: f32,
    line_step: f32,
    lines: Vec<String>,
    shaped: Vec<ShapedLine>,
}

fn fit(face: &Face<'_>, text: &str, size: f32, width: f32, height: f32) -> Option<Block> {
    let scale = size / face.units_per_em() as f32;
    let line_step = (f32::from(face.ascender()) - f32::from(face.descender()))
        .max(face.units_per_em() as f32)
        * 0.88;
    let max_lines = ((height / scale / line_step).ceil() as usize)
        .saturating_add(1)
        .max(1);
    let lines = wrap(face, text, width / scale, max_lines)?;
    let shaped: Vec<_> = lines.iter().map(|line| shaped_line(face, line)).collect();
    let mut max_width: f32 = 0.0;
    let mut top = f32::INFINITY;
    let mut bottom = f32::NEG_INFINITY;
    for (index, line) in shaped.iter().enumerate() {
        let baseline = index as f32 * line_step;
        max_width = max_width.max(line.right - line.left);
        top = top.min(baseline + line.top.unwrap_or(-line_step * 0.65));
        bottom = bottom.max(baseline + line.bottom.unwrap_or(line_step * 0.25));
    }
    let block_width = max_width * scale;
    let block_height = (bottom - top) * scale;
    if block_width > width + 0.001 || block_height > height + 0.001 {
        return None;
    }
    Some(Block {
        scale,
        width: block_width,
        top,
        height: block_height,
        line_step,
        lines,
        shaped,
    })
}

pub fn layout(
    caption: &Caption,
    face: &Face<'_>,
    [width, height]: [u32; 2],
) -> Option<CaptionLayout> {
    let text = if caption.uppercase {
        caption.text.to_uppercase()
    } else {
        caption.text.clone()
    };
    if text.trim().is_empty() {
        return None;
    }
    let width = width as f32;
    let height = height as f32;
    let short_side = width.min(height);
    let outline = caption.outline_px.min((short_side - 1.0).max(0.0) * 0.21);
    let edge_x = (width * 0.04).min(short_side * 0.09);
    let edge_y = (height * 0.04).min(short_side * 0.09);
    let available_width = (width - 2.0 * (edge_x + outline)).max(0.1);
    let block_height = if caption.auto_size {
        height * 0.47
    } else {
        height
    };
    let available_height = block_height.min(height - 2.0 * (edge_y + outline)).max(0.1);
    let size = (short_side * caption.size).max(0.01);
    let (font_px, block) = if let Some(block) =
        fit(face, &text, size, available_width, available_height)
    {
        (size, block)
    } else {
        let mut low = size.min(0.0001);
        let mut high = size;
        let mut best = fit(face, &text, low, available_width, available_height)?;
        for _ in 0..15 {
            let middle = (low + high) / 2.0;
            if let Some(candidate) = fit(face, &text, middle, available_width, available_height) {
                best = candidate;
                low = middle;
            } else {
                high = middle;
            }
        }
        (low, best)
    };

    let clamp_center = |position: f32, side: f32, extent: f32, margin: f32| {
        let lower = (extent / 2.0 + margin + outline).min(side / 2.0);
        (position * side).clamp(lower, side - lower)
    };
    let left = clamp_center(caption.position[0], width, block.width, edge_x) - block.width / 2.0;
    let top = clamp_center(caption.position[1], height, block.height, edge_y) - block.height / 2.0;
    let mut positioned = Vec::new();
    for (index, line) in block.shaped.into_iter().enumerate() {
        let extra = (block.width - (line.right - line.left) * block.scale).max(0.0);
        let offset = match caption.alignment {
            Alignment::Left => 0.0,
            Alignment::Center => extra / 2.0,
            Alignment::Right => extra,
        };
        let baseline = top + (index as f32 * block.line_step - block.top) * block.scale;
        for (id, x, y) in line.glyphs {
            positioned.push((
                id,
                left + offset + (x - line.left) * block.scale,
                baseline + y * block.scale,
            ));
        }
    }
    Some(CaptionLayout {
        bounds: Bounds {
            left: left - outline,
            top: top - outline,
            width: block.width + 2.0 * outline,
            height: block.height + 2.0 * outline,
        },
        font_px,
        outline_px: outline,
        lines: block.lines,
        positioned,
    })
}

struct Outline<'a> {
    path: &'a mut PathBuilder,
    x: f32,
    y: f32,
    scale: f32,
}

impl OutlineBuilder for Outline<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        self.path
            .move_to(self.x + x * self.scale, self.y - y * self.scale);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.path
            .line_to(self.x + x * self.scale, self.y - y * self.scale);
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.path.quad_to(
            self.x + x1 * self.scale,
            self.y - y1 * self.scale,
            self.x + x * self.scale,
            self.y - y * self.scale,
        );
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.path.cubic_to(
            self.x + x1 * self.scale,
            self.y - y1 * self.scale,
            self.x + x2 * self.scale,
            self.y - y2 * self.scale,
            self.x + x * self.scale,
            self.y - y * self.scale,
        );
    }
    fn close(&mut self) {
        self.path.close();
    }
}

pub struct Overlay {
    pub pixmap: Pixmap,
    pub layouts: Vec<(u64, CaptionLayout)>,
}

pub fn render(document: &Document, target: [u32; 2]) -> Result<Overlay> {
    let mut pixmap = Pixmap::new(target[0], target[1]).context(tr(
        "Не удалось создать поверхность отрисовки",
        "Could not create the drawing surface",
    ))?;
    let original = document.dimensions();
    let transform = Transform::from_scale(
        target[0] as f32 / original[0] as f32,
        target[1] as f32 / original[1] as f32,
    );
    let mut layouts = Vec::with_capacity(document.layers.len());
    for layer in &document.layers {
        let Some(face) = Face::from_slice(&layer.font.data, layer.font.index) else {
            continue;
        };
        let Some(layout) = layout(&layer.caption, &face, original) else {
            continue;
        };
        let mut builder = PathBuilder::new();
        let scale = layout.font_px / face.units_per_em() as f32;
        for &(id, x, y) in &layout.positioned {
            face.outline_glyph(
                id,
                &mut Outline {
                    path: &mut builder,
                    x,
                    y,
                    scale,
                },
            );
        }
        if let Some(path) = builder.finish() {
            if layout.outline_px > 0.0 && layer.caption.outline[3] > 0 {
                let [r, g, b, a] = layer.caption.outline;
                let mut paint = Paint::default();
                paint.set_color_rgba8(r, g, b, a);
                let stroke = Stroke {
                    width: 2.0 * layout.outline_px,
                    line_join: LineJoin::Round,
                    ..Stroke::default()
                };
                pixmap.stroke_path(&path, &paint, &stroke, transform, None);
            }
            let [r, g, b, a] = layer.caption.color;
            let mut paint = Paint::default();
            paint.set_color_rgba8(r, g, b, a);
            pixmap.fill_path(&path, &paint, FillRule::Winding, transform, None);
        }
        layouts.push((layer.id, layout));
    }
    Ok(Overlay { pixmap, layouts })
}

pub fn composite(image: &mut RgbaImage, overlay: &Pixmap) {
    for (destination, source) in image.pixels_mut().zip(overlay.pixels()) {
        let alpha = u32::from(source.alpha());
        if alpha == 0 {
            continue;
        }
        let behind = u32::from(destination[3]) * (255 - alpha);
        let combined = alpha * 255 + behind;
        for (channel, foreground) in [source.red(), source.green(), source.blue()]
            .into_iter()
            .enumerate()
        {
            destination[channel] = ((u32::from(foreground) * 65025
                + u32::from(destination[channel]) * behind
                + combined / 2)
                / combined)
                .min(255) as u8;
        }
        destination[3] = ((combined + 127) / 255) as u8;
    }
}
