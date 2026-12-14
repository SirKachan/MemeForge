mod canvas;
mod dialogs;
mod panels;
mod projects;

use std::{
    collections::{HashSet, VecDeque},
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};

use eframe::egui::{
    self, Color32, ColorImage, Context, FontId, Frame, Id, Key, Margin, Modifiers, PointerButton,
    Pos2, Rect, Sense, Stroke, TextureHandle, Ui, Vec2, pos2, vec2,
};
use memeforge::{
    files::{self, LEGACY_PROJECT_EXTENSION, PROJECT_EXTENSION},
    language::tr,
    model::{
        Alignment, Caption, Document, Font, Layer, MAX_CAPTIONS, MAX_TEXT_BYTES, Placement,
        Settings,
    },
    render::{Bounds, CaptionLayout},
    trf,
    worker::{Event, Preview, Task, Worker},
};

use crate::chrome::{
    self,
    ButtonStyle::{Normal, Primary, Quiet, Selected},
    *,
};

#[derive(Clone)]
struct State {
    document: Document,
    revision: u64,
    selected: Option<u64>,
}

struct Canvas {
    base: Arc<image::RgbaImage>,
    base_texture: TextureHandle,
    overlay: Option<TextureHandle>,
    layouts: Vec<(u64, CaptionLayout)>,
    source: Arc<memeforge::model::Source>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Busy {
    Open,
    Replace,
    Project,
    Font(Option<u64>),
    Save,
    Backup,
    Export,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Edit {
    Text,
    Style,
    Position,
}

enum Pending {
    New,
    Project(PathBuf),
    Close,
}

struct Drag {
    id: u64,
    offset: Vec2,
}

struct ExportForm {
    width: u32,
    original: bool,
}

struct Notice {
    message: String,
    error: bool,
    until: Instant,
}

pub struct Editor {
    worker: Worker,
    state: Option<State>,
    undo: VecDeque<State>,
    redo: Vec<State>,
    revision: u64,
    next_layer: u64,
    saved_at: Option<u64>,
    save_timer: Option<(u64, Instant)>,
    backup: Option<(PathBuf, u64)>,
    project_path: Option<PathBuf>,
    canvas: Option<Canvas>,
    busy: Option<Busy>,
    system_font: Font,
    default_font: Font,
    imported_font: Option<(PathBuf, Font)>,
    settings: Settings,
    settings_changed: Option<Instant>,
    notice: Option<Notice>,
    group: Option<(u64, Edit, Instant)>,
    export: Option<ExportForm>,
    confirm: Option<Pending>,
    allow_close: bool,
    drag: Option<Drag>,
    pan: Vec2,
    fit_scale: f32,
    focus_text: bool,

    brand: TextureHandle,
}

impl Editor {
    pub fn new(ctx: &Context, file: Option<PathBuf>) -> anyhow::Result<Self> {
        let settings = files::read_settings();
        settings.language.activate();
        let wake = ctx.clone();
        let worker = Worker::spawn(&settings, move || wake.request_repaint())?;
        let icon = image::load_from_memory(include_bytes!("../assets/memeforge.png"))?.into_rgba8();
        let brand = ctx.load_texture("brand", color_image(&icon), egui::TextureOptions::LINEAR);
        let system_font = Font::fallback();
        let mut editor = Self {
            worker,
            state: None,
            undo: VecDeque::new(),
            redo: Vec::new(),
            revision: 0,
            next_layer: 1,
            saved_at: None,
            save_timer: None,
            backup: None,
            project_path: None,
            canvas: None,
            busy: None,
            default_font: system_font.clone(),
            imported_font: None,
            system_font,
            settings,
            settings_changed: None,
            notice: None,
            group: None,
            export: None,
            confirm: None,
            allow_close: false,
            drag: None,
            pan: Vec2::ZERO,
            fit_scale: 1.0,
            focus_text: false,

            brand,
        };
        if let Some(path) = file {
            editor.open_path(path, false);
        }
        Ok(editor)
    }

    fn set_notice(&mut self, message: impl Into<String>, error: bool) {
        self.notice = Some(Notice {
            message: message.into(),
            error,
            until: Instant::now() + Duration::from_secs(if error { 12 } else { 5 }),
        });
    }

    fn send(&mut self, task: Task, busy: Busy) {
        if self.busy.is_some() {
            return;
        }
        match self.worker.send(task) {
            Ok(()) => self.busy = Some(busy),
            Err(error) => self.set_notice(error.to_string(), true),
        }
    }

    fn receive(&mut self, ctx: &Context) {
        while let Ok(event) = self.worker.events.try_recv() {
            match event {
                Event::DefaultFont { system, remembered } => {
                    if let Some((path, font)) = self.settings.last_font.clone().zip(remembered) {
                        self.default_font = font.clone();
                        self.imported_font = Some((path, font));
                    } else {
                        self.default_font = system.clone();
                    }
                    self.system_font = system;
                }
                Event::Image(source) => {
                    if self.busy == Some(Busy::Replace)
                        && let Some(mut updated) = self.state.clone()
                    {
                        updated.document.source = source;
                        self.commit(updated, None);
                    } else {
                        let top = self.make_layer(Placement::Top);
                        self.install(
                            Document {
                                source,
                                layers: vec![top],
                            },
                            None,
                        );
                        self.focus_text = true;
                    }
                    self.pan = Vec2::ZERO;
                    self.busy = None;
                }
                Event::Project(path, opened) => {
                    self.install(opened.document, Some(path));
                    if opened.unavailable_fonts.is_empty() {
                        self.set_notice(tr("Проект открыт", "Project opened"), false);
                    } else {
                        self.set_notice(
                            trf!(
                                "Заменены отсутствующие шрифты — {}",
                                "Missing fonts replaced — {}",
                                opened.unavailable_fonts.join(", ")
                            ),
                            true,
                        );
                    }
                    self.busy = None;
                }
                Event::Font(path, font) => {
                    if let Some(Busy::Font(Some(id))) = self.busy
                        && let Some(mut updated) = self.state.clone()
                        && let Some(layer) = updated.document.layer_mut(id)
                    {
                        layer.font = font.clone();
                        self.commit(updated, None);
                    }
                    self.default_font = font.clone();
                    self.imported_font = Some((path.clone(), font));
                    self.settings.last_font = Some(path);
                    self.settings_changed = Some(Instant::now());
                    self.set_notice(tr("Шрифт загружен", "Font loaded"), false);
                    self.busy = None;
                }
                Event::Saved(path, revision) => {
                    if self.busy == Some(Busy::Backup) {
                        self.busy = None;
                        self.backup = Some((path, revision));
                        self.set_notice(
                            tr(
                                "Автокопия в Документах · Ctrl+S обновит оригинал",
                                "Backup in Documents · Ctrl+S updates the original",
                            ),
                            false,
                        );
                        continue;
                    }
                    self.saved_at = Some(revision);
                    self.project_path = Some(path);
                    self.busy = None;
                    self.set_notice(tr("Проект сохранён", "Project saved"), false);
                }
                Event::Exported(path) => {
                    self.busy = None;
                    match path {
                        Some(path) => self.set_notice(
                            trf!(
                                "Сохранено — {}",
                                "Saved — {}",
                                path.file_name().unwrap_or_default().to_string_lossy()
                            ),
                            false,
                        ),
                        None => {
                            self.set_notice(tr("Изображение скопировано", "Image copied"), false)
                        }
                    }
                }
                Event::Preview(preview) => self.show_preview(ctx, preview),
                Event::Error(error) => {
                    self.busy = None;
                    self.set_notice(error, true);
                }
                Event::PreviewError(error) => self.set_notice(error, true),
            }
        }
    }

    fn show_preview(&mut self, ctx: &Context, preview: Preview) {
        let Some(state) = &self.state else { return };
        if !Arc::ptr_eq(&state.document.source, &preview.source) {
            return;
        }
        let base_texture = self
            .canvas
            .as_ref()
            .filter(|canvas| Arc::ptr_eq(&canvas.base, &preview.base))
            .map(|canvas| canvas.base_texture.clone())
            .unwrap_or_else(|| {
                ctx.load_texture(
                    "image",
                    color_image(&preview.base),
                    egui::TextureOptions::LINEAR,
                )
            });
        let (overlay, layouts) = if let Some(overlay) = preview.overlay {
            let rgba = ColorImage::from_rgba_premultiplied(
                [
                    overlay.pixmap.width() as usize,
                    overlay.pixmap.height() as usize,
                ],
                overlay.pixmap.data(),
            );
            let texture = if let Some(mut texture) = self
                .canvas
                .as_ref()
                .and_then(|canvas| canvas.overlay.clone())
            {
                texture.set(rgba, egui::TextureOptions::LINEAR);
                texture
            } else {
                ctx.load_texture("captions", rgba, egui::TextureOptions::LINEAR)
            };
            (Some(texture), overlay.layouts)
        } else {
            (None, Vec::new())
        };
        self.canvas = Some(Canvas {
            base: preview.base,
            base_texture,
            overlay,
            layouts,
            source: preview.source,
        });
    }

    fn install(&mut self, document: Document, path: Option<PathBuf>) {
        self.next_layer = document
            .layers
            .iter()
            .map(|layer| layer.id)
            .max()
            .unwrap_or(0)
            + 1;
        self.revision += 1;
        let selected = document.layers.first().map(|layer| layer.id);
        self.state = Some(State {
            document,
            revision: self.revision,
            selected,
        });
        self.saved_at = path.as_ref().map(|_| self.revision);
        self.project_path = path;
        self.backup = None;
        self.save_timer = None;
        self.undo.clear();
        self.redo.clear();
        self.canvas = None;
        self.pan = Vec2::ZERO;
        self.group = None;
        self.drag = None;
        self.refresh_preview();
    }

    fn refresh_preview(&mut self) {
        if let Some(state) = &self.state
            && let Err(error) = self.worker.preview(state.document.clone())
        {
            self.set_notice(error.to_string(), true);
        }
    }

    fn trim_undo(&mut self) {
        let mut sources = HashSet::new();
        let mut fonts = HashSet::new();
        let mut bytes = 0;
        if let Some(current) = &self.state {
            sources.insert(Arc::as_ptr(&current.document.source));
            for layer in &current.document.layers {
                fonts.insert(layer.font.data.as_ptr());
            }
        }
        let mut retain = 0;
        for previous in self.undo.iter().rev().take(48) {
            let source = &previous.document.source;
            if sources.insert(Arc::as_ptr(source)) {
                bytes += source.pixels.as_raw().len() + source.bytes.len();
            }
            for layer in &previous.document.layers {
                if fonts.insert(layer.font.data.as_ptr()) {
                    bytes += layer.font.data.len();
                }
            }
            if bytes > 320 * 1024 * 1024 && retain > 0 {
                break;
            }
            retain += 1;
        }
        self.undo.drain(..self.undo.len() - retain);
    }

    fn commit(&mut self, mut state: State, key: Option<(u64, Edit)>) {
        let now = Instant::now();
        let merge = match (key, self.group) {
            (Some((id, edit)), Some((old_id, old_edit, time))) => {
                id == old_id
                    && edit == old_edit
                    && (edit == Edit::Position
                        || now.duration_since(time) < Duration::from_millis(650))
            }
            _ => false,
        };
        self.group = key.map(|(id, edit)| (id, edit, now));
        self.revision += 1;
        state.revision = self.revision;
        if let Some(previous) = self.state.replace(state)
            && !merge
        {
            self.undo.push_back(previous);
        }
        self.redo.clear();
        self.trim_undo();
        self.refresh_preview();
    }

    fn history(&mut self, redo: bool) {
        let replacement = if redo {
            self.redo.pop()
        } else {
            self.undo.pop_back()
        };
        if let Some(replacement) = replacement {
            if let Some(current) = self.state.replace(replacement) {
                if redo {
                    self.undo.push_back(current);
                } else {
                    self.redo.push(current);
                }
            }
            self.group = None;
            self.drag = None;
            self.refresh_preview();
        }
    }

    fn dirty(&self) -> bool {
        self.state.as_ref().is_some_and(|state| {
            self.saved_at != Some(state.revision)
                && (self.saved_at.is_some()
                    || !self.undo.is_empty()
                    || state
                        .document
                        .layers
                        .iter()
                        .any(|layer| !layer.caption.text.trim().is_empty()))
        })
    }

    fn request(&mut self, request: Pending, ctx: &Context) {
        if self.confirm.is_some() || self.busy.is_some() {
            return;
        }
        if self.dirty() {
            self.confirm = Some(request);
        } else {
            self.perform(request, ctx);
        }
    }

    fn perform(&mut self, request: Pending, ctx: &Context) {
        match request {
            Pending::New => {
                self.state = None;
                self.canvas = None;
                self.undo.clear();
                self.redo.clear();
                self.project_path = None;
                self.saved_at = None;
                self.group = None;
                self.drag = None;
                self.pan = Vec2::ZERO;
            }
            Pending::Project(path) => self.send(Task::OpenProject(path), Busy::Project),
            Pending::Close => {
                self.allow_close = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    fn open_path(&mut self, path: PathBuf, replacing: bool) {
        if is_project(&path) {
            self.send(Task::OpenProject(path), Busy::Project);
        } else {
            self.send(
                Task::Image(path),
                if replacing { Busy::Replace } else { Busy::Open },
            );
        }
    }

    fn choose_image(&mut self) {
        if self.busy.is_none()
            && let Some(path) = rfd::FileDialog::new()
                .set_title(tr("Открыть изображение", "Open image"))
                .add_filter("PNG, JPEG, WebP", &["png", "jpg", "jpeg", "webp"])
                .pick_file()
        {
            self.open_path(path, self.state.is_some());
        }
    }

    fn choose_font(&mut self) {
        if self.busy.is_none()
            && let Some(path) = rfd::FileDialog::new()
                .set_title(tr("Загрузить шрифт", "Load font"))
                .add_filter(
                    tr("Шрифты TrueType и OpenType", "TrueType and OpenType fonts"),
                    &["ttf", "otf"],
                )
                .pick_file()
        {
            self.send(Task::Font(path), Busy::Font(self.selected_id()));
        }
    }

    fn selected_id(&self) -> Option<u64> {
        self.state.as_ref().and_then(|state| state.selected)
    }

    fn select(&mut self, id: u64, focus_text: bool) {
        if let Some(state) = &mut self.state {
            self.group = None;
            state.selected = Some(id);
            self.focus_text = focus_text;
        }
    }

    fn make_layer(&mut self, placement: Placement) -> Layer {
        let id = self.next_layer;
        self.next_layer += 1;
        Layer {
            id,
            caption: Caption::new(placement, String::new()),
            font: self.default_font.clone(),
        }
    }

    fn add(&mut self, placement: Placement) {
        if let Some(mut state) = self.state.clone() {
            if state.document.layers.len() >= MAX_CAPTIONS {
                self.set_notice(
                    trf!(
                        "Максимум {MAX_CAPTIONS} текстовых слоёв",
                        "Maximum of {MAX_CAPTIONS} text layers"
                    ),
                    true,
                );
                return;
            }
            let layer = self.make_layer(placement);
            state.selected = Some(layer.id);
            state.document.layers.push(layer);
            self.commit(state, None);
            self.focus_text = true;
        }
    }

    fn duplicate(&mut self) {
        if let Some(mut state) = self.state.clone()
            && let Some(id) = state.selected
            && let Some(index) = state
                .document
                .layers
                .iter()
                .position(|layer| layer.id == id)
        {
            if state.document.layers.len() >= MAX_CAPTIONS {
                self.set_notice(
                    trf!(
                        "Максимум {MAX_CAPTIONS} текстовых слоёв",
                        "Maximum of {MAX_CAPTIONS} text layers"
                    ),
                    true,
                );
                return;
            }
            let mut layer = state.document.layers[index].clone();
            layer.id = self.next_layer;
            self.next_layer += 1;
            layer.caption.position[0] = (layer.caption.position[0] + 0.035).min(0.96);
            let y = &mut layer.caption.position[1];
            *y = if *y > 0.86 { *y - 0.06 } else { *y + 0.06 };
            state.selected = Some(layer.id);
            state.document.layers.insert(index + 1, layer);
            self.commit(state, None);
        }
    }

    fn delete(&mut self) {
        if let Some(mut state) = self.state.clone()
            && let Some(id) = state.selected
            && let Some(index) = state
                .document
                .layers
                .iter()
                .position(|layer| layer.id == id)
        {
            state.document.layers.remove(index);
            state.selected = state
                .document
                .layers
                .get(index)
                .or_else(|| state.document.layers.last())
                .map(|layer| layer.id);
            self.commit(state, None);
        }
    }

    fn stem(&self) -> String {
        self.state
            .as_ref()
            .and_then(|state| {
                Path::new(&state.document.source.name)
                    .file_stem()
                    .and_then(|stem| stem.to_str())
            })
            .map_or_else(|| "meme".into(), |stem| format!("{stem}-meme"))
    }

    fn start_export(&mut self) {
        if self.busy.is_none()
            && let Some(state) = &self.state
        {
            self.export = Some(ExportForm {
                width: state.document.dimensions()[0],
                original: true,
            });
        }
    }

    fn copy(&mut self) {
        if let Some(state) = &self.state {
            self.send(
                Task::Export {
                    path: None,
                    document: state.document.clone(),
                    size: state.document.dimensions(),
                    settings: self.settings.clone(),
                },
                Busy::Export,
            );
        }
    }

    fn fit(&mut self) {
        self.pan = Vec2::ZERO;
        self.zoom(1.0);
    }

    fn zoom(&mut self, zoom: f32) {
        let zoom = zoom.clamp(0.25, 4.0);
        if (self.settings.zoom - zoom).abs() > 0.001 {
            self.settings.zoom = zoom;
            self.settings_changed = Some(Instant::now());
        }
    }

    fn inputs(&mut self, ctx: &Context) {
        if ctx.input(|input| input.viewport().close_requested())
            && !self.allow_close
            && (self.dirty() || self.busy.is_some())
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            if self.busy.is_some() {
                self.set_notice(
                    tr(
                        "Дождитесь завершения операции",
                        "Please wait for the current operation to finish",
                    ),
                    false,
                );
            } else if self.confirm.is_none() {
                self.confirm = Some(Pending::Close);
            }
        }
        if self.confirm.is_some() || self.export.is_some() {
            return;
        }
        let focused = ctx.wants_keyboard_input();
        let views = ctx.input_mut(|input| {
            let take =
                |input: &mut egui::InputState, modifiers, key| input.consume_key(modifiers, key);
            let cmd = Modifiers::COMMAND;
            let shift = cmd.plus(Modifiers::SHIFT);
            [
                take(input, cmd, Key::O),
                take(input, shift, Key::O),
                take(input, cmd, Key::S),
                take(input, shift, Key::S),
                take(input, cmd, Key::E),
                clipboard_key(input, shift, Key::C),
                clipboard_key(input, shift, Key::V)
                    || (!focused && clipboard_key(input, cmd, Key::V)),
                take(input, cmd, Key::Z),
                take(input, shift, Key::Z) || take(input, cmd, Key::Y),
                take(input, cmd, Key::N),
                take(input, cmd, Key::D),
                take(input, cmd, Key::Enter),
                !focused && take(input, Modifiers::NONE, Key::Delete),
                !focused && take(input, Modifiers::NONE, Key::Num0),
            ]
        });
        let [
            open,
            open_project,
            save,
            save_as,
            export,
            copy,
            paste,
            undo,
            redo,
            new,
            duplicate,
            add,
            delete,
            fit,
        ] = views;
        if open {
            self.choose_image();
        }
        if open_project {
            self.choose_project(ctx);
        }
        if save || save_as {
            self.save_project(save_as);
        }
        if export {
            self.start_export();
        }
        if copy {
            self.copy();
        }
        if paste {
            self.send(
                Task::Paste,
                if self.state.is_some() {
                    Busy::Replace
                } else {
                    Busy::Open
                },
            );
        }
        if undo || redo {
            self.history(redo);
        }
        if new {
            self.request(Pending::New, ctx);
        }
        if duplicate {
            self.duplicate();
        }
        if add {
            self.add(Placement::Middle);
        }
        if delete {
            self.delete();
        }
        if fit {
            self.fit();
        }
        if let Some(path) = ctx.input(|input| {
            input
                .raw
                .dropped_files
                .iter()
                .find_map(|file| file.path.clone())
        }) {
            if is_project(&path) {
                self.request(Pending::Project(path), ctx);
            } else {
                self.open_path(path, self.state.is_some());
            }
        }
    }
}

impl eframe::App for Editor {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.receive(ctx);
        self.inputs(ctx);
        if let Some(notice) = &self.notice {
            if notice.until <= Instant::now() {
                self.notice = None;
            } else {
                ctx.request_repaint_after(notice.until.saturating_duration_since(Instant::now()));
            }
        }
        if let Some(changed) = self.settings_changed {
            let delay = Duration::from_millis(450);
            if changed.elapsed() >= delay {
                if let Err(error) = files::write_settings(&self.settings) {
                    self.set_notice(
                        trf!(
                            "Настройки не сохранены: {error:#}",
                            "Could not save settings: {error:#}"
                        ),
                        true,
                    );
                }
                self.settings_changed = None;
            } else {
                ctx.request_repaint_after(delay - changed.elapsed().min(delay));
            }
        }
        let content_width = ctx.content_rect().width();
        self.toolbar(ctx);
        self.status(ctx);
        self.left_panel(ctx, (content_width * 0.175).clamp(184.0, 242.0));
        self.inspector(ctx, (content_width * 0.218).clamp(234.0, 308.0));
        self.workspace(ctx);
        self.dialogs(ctx);
        self.autosave(ctx);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if self.settings_changed.is_some() {
            let _ = files::write_settings(&self.settings);
        }
    }
}

fn clipboard_key(input: &egui::InputState, shortcut: Modifiers, key: Key) -> bool {
    // egui-winit consumes these key presses to request text from the clipboard.
    input.events.iter().any(|event| {
        matches!(
            event,
            egui::Event::Key { key: released, pressed: false, modifiers, .. }
                if *released == key && modifiers.matches_exact(shortcut)
        )
    })
}

fn color_image(image: &image::RgbaImage) -> ColorImage {
    ColorImage::from_rgba_unmultiplied(
        [image.width() as usize, image.height() as usize],
        image.as_raw(),
    )
}

fn has_extension(path: &Path, extension: &str) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case(extension))
}

fn is_project(path: &Path) -> bool {
    has_extension(path, PROJECT_EXTENSION) || has_extension(path, LEGACY_PROJECT_EXTENSION)
}

fn extension(path: PathBuf, expected: &str) -> Option<PathBuf> {
    if has_extension(&path, expected) {
        return Some(path);
    }
    let mut renamed = path.into_os_string();
    renamed.push(".");
    renamed.push(expected);
    let renamed = PathBuf::from(renamed);
    (!renamed.exists()).then_some(renamed)
}
