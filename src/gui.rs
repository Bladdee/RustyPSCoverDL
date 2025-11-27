use eframe::egui;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::thread;

use crate::config::{Config, EmulatorConfig};
use crate::downloader;

const VERSION: &str = "1.1";

enum ActiveTab {
    DuckStation,
    PCSX2,
}

pub struct PsCoverDlApp {
    config: Config,
    active_tab: ActiveTab,
    downloading: bool,

    // Channels for async operations
    download_tx: Option<Sender<()>>,
    download_rx: Option<Receiver<()>>,
}

impl PsCoverDlApp {
    pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        let config = Config::load();

        Self {
            config,
            active_tab: ActiveTab::DuckStation,
            downloading: false,
            download_tx: None,
            download_rx: None,
        }
    }

    fn render_emulator_config(
        ui: &mut egui::Ui,
        config: &mut EmulatorConfig,
        emulator_name: &str,
        downloading: bool,
        on_download: &mut Option<String>,
    ) {
        ui.heading(emulator_name);
        ui.add_space(10.0);

        // Cover Directory
        ui.horizontal(|ui| {
            ui.label("Cover Directory:");
            ui.add(egui::TextEdit::singleline(&mut config.cover_directory).desired_width(250.0));
            if ui.button("Browse").clicked() {
                if let Some(path) = rfd::FileDialog::new().pick_folder() {
                    config.cover_directory = path.display().to_string();
                }
            }
        });

        ui.add_space(5.0);

        // Game Cache
        ui.horizontal(|ui| {
            ui.label("Game Cache:      ");
            ui.add(egui::TextEdit::singleline(&mut config.game_cache).desired_width(250.0));
            if ui.button("Browse").clicked() {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("cache", &["cache"])
                    .pick_file()
                {
                    config.game_cache = path.display().to_string();
                }
            }
        });

        ui.add_space(10.0);

        // Cover Type
        ui.label("Cover Type:");
        ui.horizontal(|ui| {
            ui.radio_value(&mut config.cover_type, 0, "Default");
            ui.radio_value(&mut config.cover_type, 1, "3D");
        });

        ui.add_space(10.0);

        // Use SSL
        ui.checkbox(&mut config.use_ssl, "Use SSL");

        ui.add_space(20.0);

        // Download Button
        let button_enabled = !downloading
            && !config.cover_directory.is_empty()
            && !config.game_cache.is_empty();

        ui.add_enabled_ui(button_enabled, |ui| {
            if ui.button("Start Download").clicked() {
                *on_download = Some(emulator_name.to_string());
            }
        });

        if downloading {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Downloading...");
            });
        }
    }

    fn start_download(&mut self, emulator: &str) {
        println!("[GUI] Starting download for {}", emulator);
        self.downloading = true;

        let config = match emulator {
            "DuckStation" => self.config.duckstation.clone(),
            "PCSX2" => self.config.pcsx2.clone(),
            _ => return,
        };

        println!("[GUI] Cover directory: {}", config.cover_directory);
        println!("[GUI] Game cache: {}", config.game_cache);

        let emulator_name = emulator.to_lowercase();

        let (tx, rx) = channel();
        self.download_tx = Some(tx.clone());
        self.download_rx = Some(rx);

        // Save config before starting download
        let _ = self.config.save();

        thread::spawn(move || {
            println!("[THREAD] Download thread started");

            match downloader::download_covers(
                &config.cover_directory,
                &config.game_cache,
                config.cover_type,
                config.use_ssl,
                &emulator_name,
            ) {
                Ok(_) => println!("[THREAD] Download completed successfully"),
                Err(e) => eprintln!("[THREAD] Download error: {}", e),
            }

            let _ = tx.send(());
        });
    }
}

impl eframe::App for PsCoverDlApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Check if download is complete
        if let Some(rx) = &self.download_rx {
            if rx.try_recv().is_ok() {
                self.downloading = false;
                self.download_rx = None;
                self.download_tx = None;
            }
        }

        // Update window title (no update check now)
        let title = format!("PSCoverDL - {}", VERSION);
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));

        egui::SidePanel::left("side_panel").min_width(120.0).show(ctx, |ui| {
            ui.vertical(|ui| {
                ui.add_space(10.0);
                if ui
                    .selectable_label(
                        matches!(self.active_tab, ActiveTab::DuckStation),
                        "🎮 DuckStation",
                    )
                    .clicked()
                {
                    self.active_tab = ActiveTab::DuckStation;
                }

                ui.add_space(5.0);

                if ui
                    .selectable_label(
                        matches!(self.active_tab, ActiveTab::PCSX2),
                        "🎮 PCSX2",
                    )
                    .clicked()
                {
                    self.active_tab = ActiveTab::PCSX2;
                }
            });
        });

        let mut download_emulator: Option<String> = None;

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.add_space(10.0);
            ui.with_layout(egui::Layout::top_down(egui::Align::LEFT), |ui| {
                match self.active_tab {
                    ActiveTab::DuckStation => {
                        Self::render_emulator_config(
                            ui,
                            &mut self.config.duckstation,
                            "DuckStation",
                            self.downloading,
                            &mut download_emulator,
                        );
                    }
                    ActiveTab::PCSX2 => {
                        Self::render_emulator_config(
                            ui,
                            &mut self.config.pcsx2,
                            "PCSX2",
                            self.downloading,
                            &mut download_emulator,
                        );
                    }
                }
            });
        });

        if let Some(emulator) = download_emulator {
            self.start_download(&emulator);
        }

        ctx.request_repaint();
    }
}
