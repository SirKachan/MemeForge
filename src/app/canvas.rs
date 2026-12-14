use super::*;

impl Editor {
    pub(super) fn workspace(&mut self, ctx: &Context) {
        egui::CentralPanel::default()
            .frame(Frame::new().fill(CANVAS))
            .show(ctx, |ui| {
                let outer = ui.available_rect_before_wrap();
                let (rect, response) =
                    ui.allocate_exact_size(outer.size(), Sense::click_and_drag());
                let painter = ui.painter().with_clip_rect(rect);
                painter.line_segment(
                    [rect.left_top(), rect.left_bottom()],
                    Stroke::new(1.0_f32, EDGE),
                );
                painter.line_segment(
                    [rect.right_top(), rect.right_bottom()],
                    Stroke::new(1.0_f32, EDGE),
                );
                for x in (12..rect.width() as i32).step_by(18) {
                    for y in (12..rect.height() as i32).step_by(18) {
                        painter.circle_filled(
                            rect.min + vec2(x as f32, y as f32),
                            0.75,
                            Color32::from_rgb(35, 51, 37),
                        );
                    }
                }
                if self.state.is_some() {
                    self.draw_image(ui, ctx, rect, &response);
                } else {
                    self.welcome(ui, rect, ctx);
                }
                if ctx.input(|input| !input.raw.hovered_files.is_empty()) {
                    painter.rect_filled(rect, 0, Color32::from_rgba_unmultiplied(25, 39, 23, 218));
                    painter.rect_stroke(
                        rect.shrink(18.0),
                        16,
                        Stroke::new(2.0_f32, ACCENT),
                        egui::StrokeKind::Inside,
                    );
                    painter.text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        tr("Отпустите файл здесь", "Drop the file here"),
                        FontId::proportional(24.0),
                        ACCENT,
                    );
                }
            });
    }

    fn welcome(&mut self, ui: &mut Ui, space: Rect, ctx: &Context) {
        let size = vec2((space.width() - 34.0).clamp(280.0, 504.0), 316.0);
        let card = Rect::from_center_size(space.center() - vec2(0.0, 8.0), size);
        let painter = ui.painter();
        painter.rect_filled(
            card.translate(vec2(0.0, 9.0)),
            20,
            Color32::from_black_alpha(38),
        );
        painter.rect(
            card,
            20,
            WINDOW,
            Stroke::new(1.0_f32, EDGE),
            egui::StrokeKind::Inside,
        );
        let internal = card.shrink(12.0);
        dashed_rect(painter, internal, Color32::from_rgb(63, 83, 58));
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(card.shrink(24.0))
                .layout(egui::Layout::top_down(egui::Align::Center)),
            |ui| {
                ui.set_min_width(card.width() - 48.0);
                ui.add_space(11.0);
                let image = ui.allocate_exact_size(vec2(72.0, 63.0), Sense::hover()).0;
                ui.painter()
                    .rect_filled(image.shrink2(vec2(4.0, 0.0)), 16, ACCENT_SOFT);
                chrome::icon(
                    ui.painter(),
                    Icon::Image,
                    Rect::from_center_size(image.center(), vec2(32.0, 32.0)),
                    ACCENT,
                );
                let plus =
                    Rect::from_center_size(image.right_top() + vec2(-7.0, 9.0), vec2(21.0, 21.0));
                ui.painter().rect(
                    plus,
                    6,
                    ACCENT,
                    Stroke::new(3.0_f32, WINDOW),
                    egui::StrokeKind::Outside,
                );
                chrome::icon(ui.painter(), Icon::Plus, plus.shrink(3.0), WINDOW);
                ui.add_space(9.0);
                ui.label(strong(
                    tr("Создайте первый мем", "Create your first meme"),
                    25.0,
                    TEXT,
                ));
                ui.label(label(
                    tr("Перетащите изображение в эту область", "Drag an image here"),
                    MUTED,
                ));
                ui.add_space(12.0);
                let row = ui.available_width().min(277.0);
                let a = (row - 8.0) * 0.56;
                let b = row - a - 8.0;
                ui.allocate_ui_with_layout(
                    vec2(row, 38.0),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.add_enabled_ui(self.busy.is_none(), |ui| {
                            if button(
                                ui,
                                vec2(a, 38.0),
                                Some(Icon::Open),
                                tr("Выбрать файл", "Choose file"),
                                tr("Открыть изображение · Ctrl+O", "Open image · Ctrl+O"),
                                Primary,
                            )
                            .clicked()
                            {
                                self.choose_image();
                            }
                            if button(
                                ui,
                                vec2(b, 38.0),
                                Some(Icon::Copy),
                                tr("Вставить", "Paste"),
                                tr("Вставить изображение · Ctrl+V", "Paste image · Ctrl+V"),
                                Normal,
                            )
                            .clicked()
                            {
                                self.send(Task::Paste, Busy::Open);
                            }
                        });
                    },
                );
                ui.add_space(4.0);
                if ui
                    .link(label(
                        tr("Открыть сохранённый проект", "Open a saved project"),
                        ACCENT,
                    ))
                    .clicked()
                {
                    self.choose_project(ctx);
                }
            },
        );
    }

    fn draw_image(&mut self, ui: &Ui, ctx: &Context, area: Rect, response: &egui::Response) {
        let Some(state) = &self.state else { return };
        let original = state.document.dimensions();
        let image_size = vec2(original[0] as f32, original[1] as f32);
        let fitted = area.shrink(29.0);
        self.fit_scale = (fitted.width() / image_size.x)
            .min(fitted.height() / image_size.y)
            .max(0.001);
        let hovered = response.hovered();
        let wheel = if hovered {
            ctx.input(|input| input.smooth_scroll_delta.y)
        } else {
            0.0
        };
        if wheel != 0.0 && self.drag.is_none() {
            let previous = self.settings.zoom;
            self.zoom(previous * (wheel * 0.0038).exp());
            if let Some(cursor) = response.hover_pos() {
                let from_pointer = area.center() + self.pan - cursor;
                self.pan += from_pointer * (self.settings.zoom / previous - 1.0);
            }
        }
        let scaled = image_size * (self.fit_scale * self.settings.zoom);
        if response.dragged_by(PointerButton::Middle)
            || response.dragged_by(PointerButton::Secondary)
        {
            self.pan += ctx.input(|input| input.pointer.delta());
        }
        let max_pan = ((scaled - fitted.size()) * 0.5 + vec2(40.0, 40.0)).max(Vec2::ZERO);
        self.pan = self.pan.clamp(-max_pan, max_pan);
        let rect = Rect::from_center_size(area.center() + self.pan, scaled);
        let Some(state) = &self.state else { return };
        let painter = ui.painter().with_clip_rect(area);
        painter.rect_filled(
            rect.expand(2.0).translate(vec2(0.0, 5.0)),
            2,
            Color32::from_black_alpha(97),
        );
        let Some(canvas) = self
            .canvas
            .as_ref()
            .filter(|canvas| Arc::ptr_eq(&canvas.source, &state.document.source))
        else {
            painter.text(
                area.center(),
                egui::Align2::CENTER_CENTER,
                tr("Готовлю предпросмотр…", "Preparing preview…"),
                FontId::proportional(16.0),
                MUTED,
            );
            return;
        };
        checkerboard(&painter, rect, area);
        let uv = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
        painter.image(canvas.base_texture.id(), rect, uv, Color32::WHITE);
        if let Some(overlay) = &canvas.overlay {
            painter.image(overlay.id(), rect, uv, Color32::WHITE);
        }
        painter.rect_stroke(
            rect.expand(1.0),
            1,
            Stroke::new(1.0_f32, EDGE),
            egui::StrokeKind::Outside,
        );

        let to_rect = |bounds| layer_rect(bounds, rect, image_size);
        let visible_layer = |id| {
            state
                .document
                .layer(id)
                .is_some_and(|layer| !layer.caption.text.trim().is_empty())
        };
        if let Some(id) = state.selected
            && visible_layer(id)
            && let Some((_, layout)) = canvas.layouts.iter().find(|(layer_id, _)| *layer_id == id)
        {
            let selected = to_rect(layout.bounds).expand(4.0);
            painter.rect_stroke(
                selected,
                3,
                Stroke::new(1.25_f32, ACCENT),
                egui::StrokeKind::Outside,
            );
            for corner in [
                selected.left_top(),
                selected.right_top(),
                selected.left_bottom(),
                selected.right_bottom(),
            ] {
                painter.rect_filled(Rect::from_center_size(corner, vec2(5.0, 5.0)), 1, ACCENT);
            }
        }

        let hit = |position: Pos2| {
            canvas
                .layouts
                .iter()
                .rev()
                .find(|(id, layout)| {
                    visible_layer(*id) && to_rect(layout.bounds).expand(7.0).contains(position)
                })
                .map(|(id, layout)| (*id, to_rect(layout.bounds)))
        };
        let mut selected = None;
        if response.drag_started_by(PointerButton::Primary)
            && let Some(origin) = ctx.input(|input| input.pointer.press_origin())
            && let Some((id, bounds)) = hit(origin)
        {
            self.drag = Some(Drag {
                id,
                offset: origin - bounds.center(),
            });
            selected = Some((id, false));
        }
        if response.clicked_by(PointerButton::Primary)
            && let Some(pointer) = response.interact_pointer_pos()
            && let Some((id, _)) = hit(pointer)
        {
            selected = Some((id, response.double_clicked()));
        }
        if response
            .hover_pos()
            .is_some_and(|pointer| hit(pointer).is_some())
        {
            ctx.set_cursor_icon(if self.drag.is_some() {
                egui::CursorIcon::Grabbing
            } else {
                egui::CursorIcon::Grab
            });
        }
        if let Some((id, edit)) = selected {
            self.select(id, edit);
        }
        if let Some(drag) = &self.drag
            && response.dragged_by(PointerButton::Primary)
            && let Some(pointer) = response.interact_pointer_pos()
            && let Some(mut updated) = self.state.clone()
            && let Some(layer) = updated.document.layer_mut(drag.id)
        {
            let pos = pointer - drag.offset - rect.min;
            let snap = !ctx.input(|i| i.modifiers.alt);
            let (x, vertical) = snap_axis(pos.x, rect.width(), snap);
            let (y, horizontal) = snap_axis(pos.y, rect.height(), snap);
            let center = rect.center();
            let stroke = Stroke::new(1.5, Color32::from_rgb(0, 220, 255));
            if vertical {
                painter.vline(center.x, rect.y_range(), stroke);
            }
            if horizontal {
                painter.hline(rect.x_range(), center.y, stroke);
            }
            let position = [x, y];
            let id = drag.id;
            if layer.caption.position != position {
                layer.caption.position = position;
                self.commit(updated, Some((id, Edit::Position)));
            }
        } else if response.dragged_by(PointerButton::Primary) && self.settings.zoom > 1.0 {
            self.pan += ctx.input(|input| input.pointer.delta());
        }
        if response.drag_stopped() {
            self.drag = None;
            self.group = None;
        }
    }
}

fn snap_axis(offset: f32, size: f32, enabled: bool) -> (f32, bool) {
    if enabled && (offset - size * 0.5).abs() <= 7.0_f32.min(size * 0.1) {
        (0.5, true)
    } else {
        ((offset / size).clamp(0.0, 1.0), false)
    }
}

#[test]
fn snap_respects_screen_distance_and_override() {
    assert_eq!(snap_axis(507.0, 1000.0, true), (0.5, true));
    assert_eq!(snap_axis(42.0, 100.0, true), (0.42, false));
    assert_eq!(snap_axis(48.0, 100.0, false), (0.48, false));
    assert_eq!(snap_axis(-1.0, 100.0, true), (0.0, false));
}

fn layer_rect(bounds: Bounds, screen: Rect, original: Vec2) -> Rect {
    let scale = screen.size() / original;
    Rect::from_min_size(
        screen.min + scale * vec2(bounds.left, bounds.top),
        scale * vec2(bounds.width, bounds.height),
    )
}

fn checkerboard(painter: &egui::Painter, rect: Rect, clip: Rect) {
    const CELL: f32 = 12.0;
    let visible = rect.intersect(clip);
    painter.rect_filled(visible, 0, Color32::from_rgb(31, 43, 33));
    let first = ((visible.min - rect.min) / CELL).floor();
    let last = ((visible.max - rect.min) / CELL).ceil();
    for x in first.x as i32..last.x as i32 {
        for y in first.y as i32..last.y as i32 {
            if (x + y) % 2 == 0 {
                let cell = Rect::from_min_size(
                    rect.min + CELL * vec2(x as f32, y as f32),
                    Vec2::splat(CELL),
                );
                painter.rect_filled(cell.intersect(rect), 0, Color32::from_rgb(40, 54, 42));
            }
        }
    }
}

fn dashed_rect(painter: &egui::Painter, rect: Rect, color: Color32) {
    let stroke = Stroke::new(1.0_f32, color);
    for (from, to) in [
        (
            rect.left_top() + vec2(9.0, 0.0),
            rect.right_top() - vec2(9.0, 0.0),
        ),
        (
            rect.left_bottom() + vec2(9.0, 0.0),
            rect.right_bottom() - vec2(9.0, 0.0),
        ),
        (
            rect.left_top() + vec2(0.0, 9.0),
            rect.left_bottom() - vec2(0.0, 9.0),
        ),
        (
            rect.right_top() + vec2(0.0, 9.0),
            rect.right_bottom() - vec2(0.0, 9.0),
        ),
    ] {
        let delta = to - from;
        let stride = delta.normalized();
        let count = (delta.length() / 9.0).ceil() as usize;
        for i in 0..count {
            let distance = 9.0 * i as f32;
            painter.line_segment(
                [
                    from + stride * distance,
                    from + stride * (distance + 4.0).min(delta.length()),
                ],
                stroke,
            );
        }
    }
}
