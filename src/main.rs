#![windows_subsystem = "windows"]

mod app;
mod i18n;
mod power;
mod process_watch;
mod settings;
mod updater;

use eframe::egui;

fn main() -> eframe::Result<()> {
    let ico_bytes = include_bytes!("../assets/time-4-128.ico");
    let (win_icon, tray_icon) = load_icons(ico_bytes);

    let force_show = std::env::args().any(|a| a == "--show");
    let start_hidden = !force_show && settings::load().start_hidden;

    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([680.0, 440.0])
        .with_resizable(false)
        .with_maximize_button(false);
    if start_hidden {
        viewport = viewport.with_visible(false);
    }
    if let Some(icon) = win_icon {
        viewport = viewport.with_icon(std::sync::Arc::new(icon));
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    let title = format!("GOOT - Get Off On Time (v{})", app::APP_VERSION);
    eframe::run_native(
        &title,
        options,
        Box::new(move |cc| {
            install_vietnamese_font(&cc.egui_ctx);
            Ok(Box::new(app::GootApp::new(cc, tray_icon)))
        }),
    )
}

fn install_vietnamese_font(ctx: &egui::Context) {
    if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\segoeui.ttf") {
        let mut fonts = egui::FontDefinitions::default();
        fonts.font_data.insert(
            "segoe_ui".to_owned(),
            std::sync::Arc::new(egui::FontData::from_owned(bytes)),
        );
        fonts
            .families
            .entry(egui::FontFamily::Proportional)
            .or_default()
            .insert(0, "segoe_ui".to_owned());
        ctx.set_fonts(fonts);
    }
}

fn load_icons(bytes: &[u8]) -> (Option<egui::IconData>, Option<tray_icon::Icon>) {
    let Ok(img) = image::load_from_memory(bytes) else {
        return (None, None);
    };
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    let raw = rgba.into_raw();
    let win = egui::IconData {
        rgba: raw.clone(),
        width: w,
        height: h,
    };
    let tray = tray_icon::Icon::from_rgba(raw, w, h).ok();
    (Some(win), tray)
}
