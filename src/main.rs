mod config;
mod downloader;
mod gui;

use gui::PsCoverDlApp;

fn main() -> Result<(), eframe::Error> {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([600.0, 400.0])
            .with_resizable(true)
            .with_min_inner_size([500.0, 350.0]),
        ..Default::default()
    };

    eframe::run_native(
        "PSCoverDL",
        options,
        Box::new(|cc| Box::new(PsCoverDlApp::new(cc))),
    )
}