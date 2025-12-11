#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod theme;
mod views;
mod widgets;

use app::ProxmoxApp;
use eframe::egui;

fn main() -> eframe::Result<()> {
    // Initialize logging
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::from_default_env()
                .add_directive(tracing::Level::INFO.into()),
        )
        .init();

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1400.0, 900.0])
            .with_min_inner_size([800.0, 600.0])
            .with_title("Proxmox Manager")
            .with_icon(load_icon()),
        ..Default::default()
    };

    eframe::run_native(
        "Proxmox Manager",
        options,
        Box::new(|cc| {
            // Setup custom fonts and dark theme
            theme::setup_custom_style(&cc.egui_ctx);
            egui_extras::install_image_loaders(&cc.egui_ctx);
            Ok(Box::new(ProxmoxApp::new(cc)))
        }),
    )
}

fn load_icon() -> egui::IconData {
    // Simple default icon - orange/proxmox colored
    let size = 64;
    let mut rgba = vec![0u8; size * size * 4];

    for y in 0..size {
        for x in 0..size {
            let idx = (y * size + x) * 4;
            let dx = x as f32 - size as f32 / 2.0;
            let dy = y as f32 - size as f32 / 2.0;
            let dist = (dx * dx + dy * dy).sqrt();

            if dist < size as f32 / 2.0 - 2.0 {
                // Proxmox orange color
                rgba[idx] = 0xE5;     // R
                rgba[idx + 1] = 0x6D; // G
                rgba[idx + 2] = 0x00; // B
                rgba[idx + 3] = 255;  // A
            }
        }
    }

    egui::IconData {
        rgba,
        width: size as u32,
        height: size as u32,
    }
}
