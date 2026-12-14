#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

mod app;
mod chrome;

use std::sync::Arc;

use eframe::egui;

fn main() -> eframe::Result {
    let icon = image::load_from_memory(include_bytes!("../assets/memeforge.png"))
        .ok()
        .map(|image| {
            let rgba = image.into_rgba8();
            egui::IconData {
                width: rgba.width(),
                height: rgba.height(),
                rgba: rgba.into_raw(),
            }
        });
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("MemeForge")
        .with_inner_size([1330.0, 850.0])
        .with_min_inner_size([900.0, 580.0])
        .with_drag_and_drop(true);
    if let Some(icon) = icon {
        viewport = viewport.with_icon(Arc::new(icon));
    }
    let file = std::env::args_os().nth(1).map(std::path::PathBuf::from);
    eframe::run_native(
        "MemeForge",
        eframe::NativeOptions {
            viewport,
            ..Default::default()
        },
        Box::new(move |cc| {
            chrome::theme(&cc.egui_ctx);
            Ok(Box::new(app::Editor::new(&cc.egui_ctx, file)?))
        }),
    )
}
