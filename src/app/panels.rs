use super::*;

impl Editor {
    pub(super) fn toolbar(&mut self, ctx: &Context) {
        egui::TopBottomPanel::top("toolbar")
            .frame(panel(Margin::symmetric(20, 12)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 9.0;
                    ui.image((self.brand.id(), vec2(36.0, 36.0)));
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = -1.0;
                        ui.label(strong("MemeForge", 19.0, TEXT));
                        ui.label(label(tr("Редактор мемов", "Meme editor"), MUTED));
                    });
                    ui.add_space(19.0);
                    ui.separator();
                    ui.add_space(6.0);
                    let ready = self.busy.is_none();
                    ui.add_enabled_ui(ready, |ui| {
                        if button(
                            ui,
                            vec2(126.0, 35.0),
                            Some(Icon::Open),
                            tr("Открыть", "Open"),
                            tr(
                                "Открыть или заменить изображение · Ctrl+O",
                                "Open or replace image · Ctrl+O",
                            ),
                            Normal,
                        )
                        .clicked()
                        {
                            self.choose_image();
                        }
                    });
                    ui.menu_button(
                        egui::RichText::new(tr("Проект", "Project")).size(12.0),
                        |ui| {
                            ui.set_min_width(210.0);
                            if ui
                                .add_enabled(
                                    ready,
                                    egui::Button::new(tr("Вставить изображение", "Paste image")),
                                )
                                .clicked()
                            {
                                ui.close();
                                self.send(
                                    Task::Paste,
                                    if self.state.is_some() {
                                        Busy::Replace
                                    } else {
                                        Busy::Open
                                    },
                                );
                            }

                            if ui
                                .add_enabled(ready, egui::Button::new(tr("Новый мем", "New meme")))
                                .clicked()
                            {
                                ui.close();
                                self.request(Pending::New, ctx);
                            }
                            if ui
                                .add_enabled(
                                    ready,
                                    egui::Button::new(tr("Открыть проект…", "Open project…")),
                                )
                                .clicked()
                            {
                                ui.close();
                                self.choose_project(ctx);
                            }
                            let can_save = ready && self.state.is_some();
                            if ui
                                .add_enabled(
                                    can_save,
                                    egui::Button::new(tr("Сохранить проект", "Save project")),
                                )
                                .clicked()
                            {
                                ui.close();
                                self.save_project(false);
                            }
                            if ui
                                .add_enabled(
                                    can_save,
                                    egui::Button::new(tr(
                                        "Сохранить проект как…",
                                        "Save project as…",
                                    )),
                                )
                                .clicked()
                            {
                                ui.close();
                                self.save_project(true);
                            }
                        },
                    );
                    ui.add_space(6.0);
                    ui.add_enabled_ui(!self.undo.is_empty(), |ui| {
                        if button(
                            ui,
                            vec2(34.0, 34.0),
                            Some(Icon::Undo),
                            "",
                            tr("Отменить · Ctrl+Z", "Undo · Ctrl+Z"),
                            Quiet,
                        )
                        .clicked()
                        {
                            self.history(false);
                        }
                    });
                    ui.add_enabled_ui(!self.redo.is_empty(), |ui| {
                        if button(
                            ui,
                            vec2(34.0, 34.0),
                            Some(Icon::Redo),
                            "",
                            tr("Повторить · Ctrl+Shift+Z", "Redo · Ctrl+Shift+Z"),
                            Quiet,
                        )
                        .clicked()
                        {
                            self.history(true);
                        }
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if button(
                            ui,
                            vec2(44.0, 35.0),
                            None,
                            tr("EN", "RU"),
                            tr("Switch to English", "Переключить на русский"),
                            Normal,
                        )
                        .clicked()
                        {
                            self.settings.language = self.settings.language.other();
                            self.settings.language.activate();
                            self.settings_changed = Some(Instant::now());
                            self.notice = None;
                            ctx.request_repaint();
                        }
                        ui.add_enabled_ui(ready && self.state.is_some(), |ui| {
                            if button(
                                ui,
                                vec2(118.0, 37.0),
                                Some(Icon::Export),
                                tr("Экспорт", "Export"),
                                tr("Параметры экспорта · Ctrl+E", "Export settings · Ctrl+E"),
                                Primary,
                            )
                            .clicked()
                            {
                                self.start_export();
                            }
                            if button(
                                ui,
                                vec2(36.0, 36.0),
                                Some(Icon::Copy),
                                "",
                                tr("Скопировать мем · Ctrl+Shift+C", "Copy meme · Ctrl+Shift+C"),
                                Normal,
                            )
                            .clicked()
                            {
                                self.copy();
                            }
                        });
                    });
                });
            });
    }

    pub(super) fn status(&mut self, ctx: &Context) {
        egui::TopBottomPanel::bottom("status")
            .frame(panel(Margin::symmetric(17, 7)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if let Some(busy) = self.busy {
                        ui.spinner();
                        let text = match busy {
                            Busy::Open | Busy::Replace => tr("Читаю изображение…", "Reading image…"),
                            Busy::Project => tr("Открываю проект…", "Opening project…"),
                            Busy::Font(_) => tr("Читаю шрифт…", "Reading font…"),
                            Busy::Save | Busy::Backup => tr("Сохраняю проект…", "Saving project…"),
                            Busy::Export => tr("Готовлю изображение…", "Preparing image…"),
                        };
                        ui.label(label(text, ACCENT));
                    } else if let Some(notice) = &self.notice {
                        let color = if notice.error { ERROR } else { ACCENT };
                        ui.label(label(if notice.error { "!" } else { "•" }, color));
                        ui.add(egui::Label::new(label(&notice.message, color)).truncate())
                            .on_hover_text(&notice.message);
                    } else if let Some(state) = &self.state {
                        let [w, h] = state.document.dimensions();
                        let name = self
                            .project_path
                            .as_ref()
                            .and_then(|path| path.file_name())
                            .map_or_else(
                                || state.document.source.name.clone(),
                                |name| name.to_string_lossy().into_owned(),
                            );
                        ui.label(label(format!("{w} × {h} px"), TEXT));
                        ui.label(label("·", DIM));
                        ui.add_sized(
                            [144.0, 22.0],
                            egui::Label::new(label(&name, MUTED)).truncate(),
                        )
                        .on_hover_text(name);
                        if self.dirty() {
                            ui.label(label(tr("·  Есть изменения", "·  Unsaved changes"), DIM));
                        }
                    } else {
                        ui.label(label("PNG  /  JPEG  /  WebP", MUTED));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add_enabled_ui(self.state.is_some(), |ui| {
                            if button(
                                ui,
                                vec2(31.0, 28.0),
                                Some(Icon::Fit),
                                "",
                                tr("Вписать в окно · 0", "Fit to window · 0"),
                                Quiet,
                            )
                            .clicked()
                            {
                                self.fit();
                            }
                            if button(
                                ui,
                                vec2(29.0, 28.0),
                                Some(Icon::Plus),
                                "",
                                tr("Приблизить", "Zoom in"),
                                Quiet,
                            )
                            .clicked()
                            {
                                self.zoom(self.settings.zoom * 1.2);
                            }
                            let scale = self.fit_scale * self.settings.zoom * 100.0;
                            let scale = if scale >= 10.0 {
                                format!("{scale:.0}%")
                            } else {
                                format!("{scale:.1}%")
                            };
                            if button(
                                ui,
                                vec2(55.0, 28.0),
                                None,
                                &scale,
                                tr("Масштаб относительно размера изображения. Нажмите для подгонки.", "Zoom relative to the original image size. Click to fit."),
                                Normal,
                            )
                            .clicked()
                            {
                                self.fit();
                            }
                            if button(
                                ui,
                                vec2(29.0, 28.0),
                                Some(Icon::Minus),
                                "",
                                tr("Отдалить", "Zoom out"),
                                Quiet,
                            )
                            .clicked()
                            {
                                self.zoom(self.settings.zoom / 1.2);
                            }
                        });
                        if self.state.is_none() {
                            ui.label(label(tr("Изображение не открыто", "No image open"), DIM));
                        }
                    });
                });
            });
    }

    pub(super) fn left_panel(&mut self, ctx: &Context, width: f32) {
        egui::SidePanel::left("layers")
            .resizable(false)
            .exact_width(width)
            .frame(panel(Margin::symmetric(16, 20)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(strong(tr("Слои текста", "Text layers"), 17.0, TEXT));
                    let count = self
                        .state
                        .as_ref()
                        .map_or(0, |state| state.document.layers.len());
                    Frame::new()
                        .fill(SURFACE)
                        .stroke(Stroke::new(1.0_f32, EDGE))
                        .corner_radius(6)
                        .inner_margin(Margin::symmetric(6, 2))
                        .show(ui, |ui| {
                            ui.label(label(count.to_string(), MUTED));
                        });
                });
                ui.add_space(12.0);
                ui.label(strong(tr("Добавить надпись", "Add caption"), 12.0, MUTED));
                let size = (ui.available_width() - 12.0) / 3.0;
                ui.add_enabled_ui(self.state.is_some(), |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        for (icon, placement, text) in [
                            (Icon::Top, Placement::Top, tr("Верх", "Top")),
                            (Icon::Center, Placement::Middle, tr("Центр", "Center")),
                            (Icon::Bottom, Placement::Bottom, tr("Низ", "Bottom")),
                        ] {
                            if ui
                                .vertical(|ui| {
                                    let clicked =
                                        button(ui, vec2(size, 37.0), Some(icon), "", text, Normal)
                                            .clicked();
                                    ui.allocate_ui_with_layout(
                                        vec2(size, 17.0),
                                        egui::Layout::top_down(egui::Align::Center),
                                        |ui| {
                                            ui.label(label(text, MUTED));
                                        },
                                    );
                                    clicked
                                })
                                .inner
                            {
                                self.add(placement);
                            }
                        }
                    });
                });
                ui.add_space(9.0);
                ui.separator();
                ui.add_space(7.0);
                if let Some(state) = &self.state {
                    let mut select = None;
                    let list_height = (ui.available_height() - 65.0).max(0.0);
                    egui::ScrollArea::vertical()
                        .id_salt("layer list")
                        .max_height(list_height)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            if state.document.layers.is_empty() {
                                empty_panel(
                                    ui,
                                    Icon::Text,
                                    tr("Нет надписей", "No captions"),
                                    tr("Выберите место добавления", "Choose a position"),
                                );
                            }
                            for layer in state.document.layers.iter().rev() {
                                let name = layer
                                    .caption
                                    .text
                                    .lines()
                                    .find(|line| !line.trim().is_empty())
                                    .unwrap_or(tr("Пустая надпись", "Empty caption"));
                                let selected = state.selected == Some(layer.id);
                                let foreground = if selected { ACCENT } else { MUTED };
                                let (rect, response) = ui.allocate_exact_size(
                                    vec2(ui.available_width(), 46.0),
                                    Sense::click(),
                                );
                                response.widget_info(|| {
                                    egui::WidgetInfo::labeled(
                                        egui::WidgetType::SelectableLabel,
                                        true,
                                        name,
                                    )
                                });
                                let fill = if selected {
                                    ACCENT_SOFT
                                } else if response.hovered() {
                                    SURFACE
                                } else {
                                    PANEL
                                };
                                ui.painter().rect(
                                    rect,
                                    9,
                                    fill,
                                    Stroke::new(
                                        1.0_f32,
                                        if selected || response.has_focus() {
                                            foreground
                                        } else {
                                            EDGE
                                        },
                                    ),
                                    egui::StrokeKind::Inside,
                                );
                                let icon_rect = Rect::from_center_size(
                                    pos2(rect.left() + 21.0, rect.center().y),
                                    vec2(17.0, 17.0),
                                );
                                chrome::icon(ui.painter(), Icon::Text, icon_rect, foreground);
                                let title_rect = Rect::from_min_max(
                                    pos2(rect.left() + 38.0, rect.top()),
                                    pos2(rect.right() - 10.0, rect.bottom()),
                                );
                                ui.scope_builder(
                                    egui::UiBuilder::new()
                                        .max_rect(title_rect)
                                        .layout(egui::Layout::left_to_right(egui::Align::Center)),
                                    |ui| {
                                        ui.add(
                                            egui::Label::new(strong(
                                                name,
                                                12.0,
                                                if selected { TEXT } else { MUTED },
                                            ))
                                            .truncate()
                                            .selectable(false),
                                        );
                                    },
                                );
                                if response.double_clicked() {
                                    select = Some((layer.id, true));
                                } else if response.clicked() {
                                    select = Some((layer.id, false));
                                }
                            }
                        });
                    if let Some((id, edit)) = select {
                        self.select(id, edit);
                    }
                    ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                        ui.add_enabled_ui(self.selected_id().is_some(), |ui| {
                            ui.horizontal(|ui| {
                                let width = ui.available_width() - 46.0;
                                if button(
                                    ui,
                                    vec2(width, 35.0),
                                    Some(Icon::Copy),
                                    tr("Дублировать", "Duplicate"),
                                    tr("Дублировать слой · Ctrl+D", "Duplicate layer · Ctrl+D"),
                                    Normal,
                                )
                                .clicked()
                                {
                                    self.duplicate();
                                }
                                if button(
                                    ui,
                                    vec2(38.0, 35.0),
                                    Some(Icon::Trash),
                                    "",
                                    tr("Удалить слой · Delete", "Delete layer · Delete"),
                                    Normal,
                                )
                                .clicked()
                                {
                                    self.delete();
                                }
                            });
                        });
                    });
                } else {
                    empty_panel(
                        ui,
                        Icon::Text,
                        tr("Здесь будут надписи", "Captions appear here"),
                        tr("Сначала откройте изображение", "Open an image first"),
                    );
                }
            });
    }

    pub(super) fn inspector(&mut self, ctx: &Context, width: f32) {
        egui::SidePanel::right("inspector")
            .resizable(false)
            .exact_width(width)
            .frame(panel(Margin::symmetric(18, 20)))
            .show(ctx, |ui| {
                ui.label(strong(tr("Параметры", "Properties"), 17.0, TEXT));
                ui.add_space(6.0);
                let Some(state) = self.state.clone() else {
                    ui.separator();
                    ui.add_space(8.0);
                    empty_panel(
                        ui,
                        Icon::Settings,
                        tr("Нет активного слоя", "No active layer"),
                        tr(
                            "Настройки появятся после выбора надписи",
                            "Select a caption to see its settings",
                        ),
                    );
                    return;
                };
                let Some(id) = state.selected else {
                    ui.separator();
                    ui.add_space(8.0);
                    empty_panel(
                        ui,
                        Icon::Text,
                        tr("Выберите надпись", "Select a caption"),
                        tr(
                            "Добавьте или выберите слой слева",
                            "Add or select a layer on the left",
                        ),
                    );
                    return;
                };
                let dimensions = state.document.dimensions();
                let short_side = dimensions[0].min(dimensions[1]) as f32;
                let mut updated = state;
                let Some(layer) = updated.document.layer_mut(id) else {
                    return;
                };
                let before = layer.caption.clone();
                let original_font = layer.font.clone();
                let mut upload = false;
                let mut preferred = None;
                egui::ScrollArea::vertical()
                    .id_salt("inspector scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.label(strong(tr("Текст", "Text"), 12.0, MUTED));
                        let response = ui.add_sized(
                            [ui.available_width(), 98.0],
                            egui::TextEdit::multiline(&mut layer.caption.text)
                                .id(Id::new("caption").with(id))
                                .font(FontId::proportional(14.0))
                                .hint_text(tr("Введите надпись…", "Enter a caption…"))
                                .char_limit(MAX_TEXT_BYTES)
                                .margin(Margin::symmetric(10, 9)),
                        );
                        if self.focus_text {
                            response.request_focus();
                            self.focus_text = false;
                        }
                        if layer.caption.text.len() > MAX_TEXT_BYTES {
                            let boundary = layer.caption.text.floor_char_boundary(MAX_TEXT_BYTES);
                            layer.caption.text.truncate(boundary);
                        }
                        ui.checkbox(
                            &mut layer.caption.uppercase,
                            tr("Верхний регистр", "Uppercase"),
                        );
                        ui.add_space(4.0);
                        ui.separator();
                        ui.add_space(4.0);
                        ui.label(strong(tr("Шрифт", "Font"), 12.0, MUTED));
                        ui.horizontal(|ui| {
                            let name = layer.font.name.clone();
                            egui::ComboBox::from_id_salt("font")
                                .width((ui.available_width() - 50.0).max(60.0))
                                .selected_text(name)
                                .show_ui(ui, |ui| {
                                    if ui
                                        .selectable_label(
                                            layer.font == self.system_font,
                                            trf!(
                                                "{} · стандартный",
                                                "{} · default",
                                                self.system_font.name
                                            ),
                                        )
                                        .clicked()
                                    {
                                        layer.font = self.system_font.clone();
                                        preferred = Some((None, self.system_font.clone()));
                                    }
                                    if let Some((path, font)) = &self.imported_font
                                        && ui
                                            .selectable_label(
                                                layer.font == *font,
                                                font.name.clone(),
                                            )
                                            .clicked()
                                    {
                                        layer.font = font.clone();
                                        preferred = Some((Some(path.clone()), font.clone()));
                                    }
                                });
                            upload = button(
                                ui,
                                vec2(34.0, 30.0),
                                Some(Icon::Upload),
                                "",
                                tr(
                                    "Загрузить свой шрифт TTF или OTF",
                                    "Load a custom TTF or OTF font",
                                ),
                                Normal,
                            )
                            .clicked();
                        });
                        ui.checkbox(
                            &mut layer.caption.auto_size,
                            tr("Автоподбор размера", "Auto-fit text"),
                        )
                        .on_hover_text(tr(
                            "Уменьшает текст при длинной надписи и сохраняет поля изображения",
                            "Shrink long captions to keep them inside the image margins",
                        ));
                        let mut font_size = layer.caption.size * short_side;
                        let font_label = if layer.caption.auto_size {
                            tr("Максимальный размер", "Maximum size")
                        } else {
                            tr("Размер текста", "Text size")
                        };
                        ui.label(label(font_label, MUTED));
                        ui.add(
                            egui::Slider::new(
                                &mut font_size,
                                (short_side * 0.005)..=short_side.max(1.0),
                            )
                            .logarithmic(true)
                            .suffix(" px")
                            .max_decimals(1),
                        );
                        layer.caption.size = (font_size / short_side).clamp(0.005, 1.0);
                        if let Some(layout) = self.canvas.as_ref().and_then(|canvas| {
                            canvas.layouts.iter().find(|(layer_id, _)| *layer_id == id)
                        }) && layout.1.font_px < font_size - 0.7
                        {
                            ui.label(label(
                                trf!(
                                    "В кадре {:.1} px",
                                    "Rendered size {:.1} px",
                                    layout.1.font_px
                                ),
                                DIM,
                            ));
                        }
                        ui.add_space(4.0);
                        ui.separator();
                        ui.add_space(4.0);
                        ui.label(strong(tr("Выравнивание", "Alignment"), 12.0, MUTED));
                        ui.horizontal(|ui| {
                            let width = (ui.available_width() - 16.0) / 3.0;
                            for (value, icon, name) in [
                                (
                                    Alignment::Left,
                                    Icon::Left,
                                    tr("По левому краю", "Align left"),
                                ),
                                (Alignment::Center, Icon::Middle, tr("По центру", "Center")),
                                (
                                    Alignment::Right,
                                    Icon::Right,
                                    tr("По правому краю", "Align right"),
                                ),
                            ] {
                                if button(
                                    ui,
                                    vec2(width, 31.0),
                                    Some(icon),
                                    "",
                                    name,
                                    if layer.caption.alignment == value {
                                        Selected
                                    } else {
                                        Normal
                                    },
                                )
                                .clicked()
                                {
                                    layer.caption.alignment = value;
                                }
                            }
                        });
                        ui.add_space(4.0);
                        ui.separator();
                        ui.add_space(4.0);
                        if button(
                            ui,
                            vec2(ui.available_width(), 32.0),
                            Some(Icon::Center),
                            tr("В центр холста", "Center on canvas"),
                            tr("По центру обеих осей", "Center horizontally and vertically"),
                            Normal,
                        )
                        .clicked()
                        {
                            layer.caption.position = [0.5, 0.5];
                        }
                        color_row(
                            ui,
                            tr("Цвет текста", "Text color"),
                            &mut layer.caption.color,
                        );
                        color_row(
                            ui,
                            tr("Цвет обводки", "Outline color"),
                            &mut layer.caption.outline,
                        );
                        ui.label(label(tr("Толщина обводки", "Outline width"), MUTED));
                        ui.add(
                            egui::Slider::new(&mut layer.caption.outline_px, 0.0..=100.0)
                                .logarithmic(true)
                                .suffix(" px")
                                .max_decimals(1),
                        );
                        ui.add_space(6.0);
                        if button(
                            ui,
                            vec2(ui.available_width(), 35.0),
                            Some(Icon::Undo),
                            tr("Сбросить оформление", "Reset style"),
                            tr(
                                "Вернуть стандартные параметры выбранной надписи",
                                "Restore the default style for this caption",
                            ),
                            Normal,
                        )
                        .clicked()
                        {
                            layer.caption.reset_style();
                            layer.font = self.system_font.clone();
                        }
                    });
                if layer.caption != before || layer.font != original_font {
                    let edit = if layer.caption.text != before.text {
                        Edit::Text
                    } else {
                        Edit::Style
                    };
                    self.commit(updated, Some((id, edit)));
                }
                if let Some((path, font)) = preferred {
                    self.default_font = font;
                    self.settings.last_font = path;
                    self.settings_changed = Some(Instant::now());
                }
                if upload {
                    self.choose_font();
                }
            });
    }
}

fn empty_panel(ui: &mut Ui, icon: Icon, title: &str, subtitle: &str) {
    Frame::new()
        .fill(SURFACE)
        .stroke(Stroke::new(1.0_f32, EDGE))
        .corner_radius(10)
        .inner_margin(Margin::same(13))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.vertical(|ui| {
                let bounds = ui.allocate_exact_size(vec2(19.0, 19.0), Sense::hover()).0;
                chrome::icon(ui.painter(), icon, bounds, DIM);
                ui.label(strong(title, 12.0, MUTED));
                ui.label(label(subtitle, DIM).size(11.0));
            });
        });
}

fn color_row(ui: &mut Ui, text: &str, rgba: &mut [u8; 4]) {
    ui.horizontal(|ui| {
        ui.color_edit_button_srgba_unmultiplied(rgba);
        ui.label(label(text, MUTED));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                label(
                    format!("#{:02X}{:02X}{:02X}", rgba[0], rgba[1], rgba[2]),
                    DIM,
                )
                .monospace(),
            );
        });
    });
}

#[test]
fn toolbar_switches_both_ways() {
    use egui::{Event, RawInput, Shape};
    use memeforge::language::Language;

    let ctx = Context::default();
    chrome::theme(&ctx);
    let mut editor = Editor::new(&ctx, None).unwrap();
    editor.settings.language = Language::Russian;
    editor.settings.language.activate();

    let mut render = |events| {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(900.0, 580.0))),
            events,
            ..Default::default()
        };
        ctx.run(input, |ctx| editor.toolbar(ctx))
            .shapes
            .into_iter()
            .filter_map(|shape| match shape.shape {
                Shape::Text(t) => Some((t.galley.text().to_owned(), t.pos + t.galley.size() / 2.0)),
                _ => None,
            })
            .collect::<std::collections::HashMap<_, _>>()
    };
    for (button, label) in [("EN", "Open"), ("RU", "Открыть")] {
        let pos = render(vec![])[button];
        for pressed in [true, false] {
            render(vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ]);
        }
        assert!(render(vec![]).contains_key(label));
    }
}
