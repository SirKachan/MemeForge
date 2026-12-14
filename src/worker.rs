use crate::language::tr;
use std::{
    path::PathBuf,
    sync::{
        Arc, Mutex,
        mpsc::{self, Receiver, Sender},
    },
};

use anyhow::{Context, Result};
use image::RgbaImage;

use crate::{
    files,
    model::{Document, Font, Settings, Source},
    render::{self, Overlay},
};

pub enum Task {
    Image(PathBuf),
    Paste,
    OpenProject(PathBuf),
    Font(PathBuf),
    SaveProject {
        path: PathBuf,
        document: Document,
        revision: u64,
    },
    Export {
        path: Option<PathBuf>,
        document: Document,
        size: [u32; 2],
        settings: Settings,
    },
    Preview,
}

pub enum Event {
    DefaultFont {
        system: Font,
        remembered: Option<Font>,
    },
    Image(Arc<Source>),
    Project(PathBuf, files::OpenedProject),
    Font(PathBuf, Font),
    Saved(PathBuf, u64),
    Exported(Option<PathBuf>),
    Preview(Preview),
    PreviewError(String),
    Error(String),
}

pub struct Preview {
    pub source: Arc<Source>,
    pub base: Arc<RgbaImage>,
    pub overlay: Option<Overlay>,
}

type PendingPreview = Arc<Mutex<Option<Document>>>;

pub struct Worker {
    commands: Sender<Task>,
    pub events: Receiver<Event>,
    pending: PendingPreview,
}

impl Worker {
    pub fn spawn(settings: &Settings, notify: impl Fn() + Send + 'static) -> Result<Self> {
        let (commands, tasks) = mpsc::channel();
        let (replies, events) = mpsc::channel();
        let pending: PendingPreview = Arc::default();
        let preview = Arc::clone(&pending);
        let last_font = settings.last_font.clone();
        std::thread::Builder::new()
            .name("memeforge-worker".into())
            .spawn(move || {
                let publish = |event| {
                    let sent = replies.send(event).is_ok();
                    if sent {
                        notify();
                    }
                    sent
                };
                let system = Font::system_default();
                let remembered = last_font
                    .as_deref()
                    .and_then(|path| files::open_font(path).ok());
                if !publish(Event::DefaultFont { system, remembered }) {
                    return;
                }
                let mut clipboard = None;
                let mut cached = None;
                while let Ok(task) = tasks.recv() {
                    if matches!(task, Task::Preview) {
                        let current = preview.lock().ok().and_then(|mut slot| slot.take());
                        if let Some(document) = current {
                            let outcome = draw_preview(document, &mut cached);
                            let event = match outcome {
                                Ok(preview) => Event::Preview(preview),
                                Err(error) => Event::PreviewError(format!("{error:#}")),
                            };
                            if !publish(event) {
                                break;
                            }
                        }
                        continue;
                    }
                    let event = run(task, &mut clipboard)
                        .unwrap_or_else(|error| Event::Error(format!("{error:#}")));
                    if !publish(event) {
                        break;
                    }
                }
            })
            .context(tr(
                "Не удалось запустить обработчик изображений",
                "Could not start the image worker",
            ))?;
        Ok(Self {
            commands,
            events,
            pending,
        })
    }

    pub fn send(&self, task: Task) -> Result<()> {
        self.commands.send(task).map_err(|_| {
            anyhow::anyhow!(tr(
                "Обработчик изображений недоступен",
                "Image worker unavailable"
            ))
        })
    }

    pub fn preview(&self, document: Document) -> Result<()> {
        let mut slot = self
            .pending
            .lock()
            .map_err(|_| anyhow::anyhow!(tr("Предпросмотр недоступен", "Preview unavailable")))?;
        let wake = slot.is_none();
        *slot = Some(document);
        if wake {
            self.send(Task::Preview)?;
        }
        Ok(())
    }
}

fn draw_preview(
    document: Document,
    cached: &mut Option<(Arc<Source>, Arc<RgbaImage>)>,
) -> Result<Preview> {
    let source = Arc::clone(&document.source);
    let dimensions = files::scaled_size(document.dimensions(), files::PREVIEW_EDGE);
    let base = match cached {
        Some((old_source, image)) if Arc::ptr_eq(old_source, &source) => Arc::clone(image),
        _ => {
            let image = Arc::new(if dimensions == document.dimensions() {
                source.pixels.clone()
            } else {
                files::resized(&source.pixels, dimensions)
            });
            *cached = Some((Arc::clone(&source), Arc::clone(&image)));
            image
        }
    };
    let overlay = if document.layers.is_empty() {
        None
    } else {
        Some(render::render(&document, dimensions)?)
    };
    Ok(Preview {
        source,
        base,
        overlay,
    })
}

fn run(task: Task, clipboard: &mut Option<arboard::Clipboard>) -> Result<Event> {
    Ok(match task {
        Task::Image(path) => Event::Image(Arc::new(files::open_image(&path)?)),
        Task::Paste => Event::Image(Arc::new(files::clipboard_source()?)),
        Task::OpenProject(path) => {
            let document = files::open_project(&path)?;
            Event::Project(path, document)
        }
        Task::Font(path) => {
            let font = files::open_font(&path)?;
            Event::Font(path, font)
        }
        Task::SaveProject {
            path,
            document,
            revision,
        } => {
            files::save_project(&path, &document)?;
            Event::Saved(path, revision)
        }
        Task::Export {
            path,
            document,
            size,
            settings,
        } => {
            let pixels = files::export_pixels(&document, size)?;
            if let Some(path) = &path {
                files::atomic_write(path, |out| {
                    files::encode(
                        &pixels,
                        out,
                        settings.format,
                        settings.quality,
                        settings.lossless_webp,
                    )
                })?;
            } else {
                if clipboard.is_none() {
                    *clipboard = Some(
                        arboard::Clipboard::new()
                            .context(tr("Буфер обмена недоступен", "Clipboard unavailable"))?,
                    );
                }
                let clipboard = clipboard
                    .as_mut()
                    .context(tr("Буфер обмена недоступен", "Clipboard unavailable"))?;
                files::copy_image(clipboard, pixels)?;
            }
            Event::Exported(path)
        }
        Task::Preview => anyhow::bail!(tr("Недопустимая операция", "Invalid operation")),
    })
}
