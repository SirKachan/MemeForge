use super::*;

impl Editor {
    pub(super) fn dialogs(&mut self, ctx: &Context) {
        if self.confirm.is_some() {
            let mut discard = false;
            let mut cancel = false;
            let modal = egui::Modal::new(Id::new("discard")).show(ctx, |ui| {
                ui.set_width(335.0);
                ui.label(strong(
                    tr(
                        "Оставить изменения без сохранения?",
                        "Discard unsaved changes?",
                    ),
                    17.0,
                    TEXT,
                ));
                ui.add_space(8.0);
                ui.label(label(
                    tr(
                        "Последние правки будут потеряны.",
                        "Your latest edits will be lost.",
                    ),
                    MUTED,
                ));
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    cancel = button(
                        ui,
                        vec2(120.0, 36.0),
                        None,
                        tr("Вернуться", "Go back"),
                        "",
                        Normal,
                    )
                    .clicked();
                    discard = button(
                        ui,
                        vec2(151.0, 36.0),
                        None,
                        tr("Продолжить", "Continue"),
                        "",
                        Primary,
                    )
                    .clicked();
                });
            });
            if discard {
                if let Some(request) = self.confirm.take() {
                    self.perform(request, ctx);
                }
            } else if cancel || modal.should_close() {
                self.confirm = None;
            }
        }

        let Some(mut form) = self.export.take() else {
            return;
        };
        let Some(state) = self.state.clone() else {
            return;
        };
        let before = self.settings.clone();
        let dimensions = state.document.dimensions();
        let mut save = false;
        let mut copy = false;
        let mut cancel = false;
        let mut size = Ok(dimensions);
        let modal = egui::Modal::new(Id::new("export")).show(ctx, |ui| {
            ui.set_width(338.0);
            ui.label(strong(
                tr("Экспорт изображения", "Export image"),
                19.0,
                TEXT,
            ));
            ui.add_space(7.0);
            ui.horizontal(|ui| {
                ui.label(label(tr("Формат", "Format"), MUTED));
                egui::ComboBox::from_id_salt("export format")
                    .selected_text(self.settings.format.label())
                    .show_ui(ui, |ui| {
                        for format in memeforge::model::Format::ALL {
                            ui.selectable_value(&mut self.settings.format, format, format.label());
                        }
                    });
            });
            use memeforge::model::Format;
            if self.settings.format == Format::WebP {
                ui.checkbox(
                    &mut self.settings.lossless_webp,
                    tr("Сжатие без потерь", "Lossless compression"),
                );
            }
            if self.settings.format == Format::Jpeg
                || (self.settings.format == Format::WebP && !self.settings.lossless_webp)
            {
                ui.add(
                    egui::Slider::new(&mut self.settings.quality, 1..=100)
                        .text(tr("Качество", "Quality"))
                        .suffix("%"),
                );
            }
            if self.settings.format == Format::Jpeg {
                ui.label(label(
                    tr(
                        "Прозрачные области сохраняются на белом фоне.",
                        "Transparent areas will have a white background.",
                    ),
                    MUTED,
                ));
            }
            ui.separator();
            ui.checkbox(
                &mut form.original,
                tr("Исходное разрешение", "Original resolution"),
            );
            if !form.original {
                ui.horizontal(|ui| {
                    ui.label(label(tr("Ширина", "Width"), MUTED));
                    ui.add(
                        egui::DragValue::new(&mut form.width)
                            .range(1..=files::MAX_EDGE)
                            .speed(1.0)
                            .suffix(" px"),
                    );
                });
                size = files::proportional_size(dimensions, form.width);
            }
            let webp_too_large = size.as_ref().is_ok_and(|[w, h]| {
                self.settings.format == Format::WebP && (*w > 16383 || *h > 16383)
            });
            match &size {
                Ok([w, h]) if webp_too_large => {
                    ui.label(label(
                        trf!(
                            "{w} × {h} px · предел WebP — 16 383 px",
                            "{w} × {h} px · WebP limit — 16,383 px"
                        ),
                        ERROR,
                    ));
                }
                Ok([w, h]) => {
                    ui.label(label(format!("{w} × {h} px"), ACCENT));
                }
                Err(error) => {
                    ui.label(label(error.to_string(), ERROR));
                }
            }
            ui.add_space(7.0);
            ui.horizontal(|ui| {
                cancel = button(
                    ui,
                    vec2(68.0, 37.0),
                    None,
                    tr("Отмена", "Cancel"),
                    "",
                    Quiet,
                )
                .clicked();
                ui.add_enabled_ui(size.is_ok(), |ui| {
                    copy = button(
                        ui,
                        vec2(116.0, 37.0),
                        Some(Icon::Copy),
                        tr("Копировать", "Copy"),
                        tr(
                            "Копировать в выбранном разрешении",
                            "Copy at the selected resolution",
                        ),
                        Normal,
                    )
                    .clicked();
                });
                ui.add_enabled_ui(size.is_ok() && !webp_too_large, |ui| {
                    save = button(
                        ui,
                        vec2(131.0, 37.0),
                        Some(Icon::Export),
                        tr("Сохранить…", "Save…"),
                        "",
                        Primary,
                    )
                    .clicked();
                });
            });
        });
        if before.format != self.settings.format
            || before.quality != self.settings.quality
            || before.lossless_webp != self.settings.lossless_webp
        {
            self.settings_changed = Some(Instant::now());
        }
        if cancel || modal.should_close() {
            return;
        }
        if let Ok(size) = size
            && (save || copy)
        {
            let path = if save {
                let format = self.settings.format;
                let ext = format.extension();
                let filters: &[&str] = if ext == "jpg" {
                    &["jpg", "jpeg"]
                } else {
                    std::slice::from_ref(&ext)
                };
                rfd::FileDialog::new()
                    .set_title(tr("Сохранить изображение", "Save image"))
                    .set_file_name(format!("{}.{ext}", self.stem()))
                    .add_filter(format.label(), filters)
                    .save_file()
            } else {
                None
            };
            if copy {
                self.send(
                    Task::Export {
                        path: None,
                        document: state.document,
                        size,
                        settings: self.settings.clone(),
                    },
                    Busy::Export,
                );
                return;
            }
            if let Some(path) = path {
                let ext = self.settings.format.extension();
                let jpeg = ext == "jpg" && has_extension(&path, "jpeg");
                if let Some(path) = if jpeg {
                    Some(path)
                } else {
                    extension(path, ext)
                } {
                    self.send(
                        Task::Export {
                            path: Some(path),
                            document: state.document,
                            size,
                            settings: self.settings.clone(),
                        },
                        Busy::Export,
                    );
                    return;
                }
                self.set_notice(
                    tr(
                        "Укажите расширение выбранного формата в имени файла",
                        "Use the file extension for the selected format",
                    ),
                    true,
                );
            }
        }
        self.export = Some(form);
    }
}
