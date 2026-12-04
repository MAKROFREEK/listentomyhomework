use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use eframe::egui;

use crate::app_data::{AppData, content_hash};
use crate::library::{DocumentRecord, Format, Library};

pub struct ReaderApp {
    fullscreen: bool,
    show_about: bool,
    show_recents: bool,
    volume: f32,
    library: Option<Library>,
    current: Option<DocumentRecord>,
    recents: Vec<DocumentRecord>,
    error: Option<String>,
}

impl Default for ReaderApp {
    fn default() -> Self {
        Self {
            fullscreen: false,
            show_about: false,
            show_recents: false,
            volume: 1.0,
            library: None,
            current: None,
            recents: Vec::new(),
            error: None,
        }
    }
}

impl ReaderApp {
    pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        let mut app = Self::default();
        app.start_library();
        app
    }

    fn start_library(&mut self) {
        let Some(data) = AppData::resolve() else {
            self.error = Some("Cannot resolve the app data directory.".to_owned());
            return;
        };

        if let Err(error) = data.ensure() {
            self.error = Some(format!("Cannot create the app data directory: {error}"));
            return;
        }

        match Library::open(data.root.join("library.db")) {
            Ok(library) => {
                self.library = Some(library);
                self.refresh_recents();
            }
            Err(error) => self.error = Some(format!("Cannot open the library: {error}")),
        }
    }

    fn refresh_recents(&mut self) {
        let result = self.library.as_ref().map(|library| library.recents());

        match result {
            Some(Ok(recents)) => self.recents = recents,
            Some(Err(error)) => self.error = Some(format!("Cannot read recents: {error}")),
            None => {}
        }
    }

    fn open_dialog(&mut self) {
        let path = rfd::FileDialog::new()
            .add_filter("Documents", &["epub", "pdf", "md", "markdown", "txt"])
            .pick_file();

        if let Some(path) = path {
            self.open_path(path);
        }
    }

    fn open_path(&mut self, path: PathBuf) {
        let Some(library) = self.library.as_ref() else {
            self.error = Some("The library is unavailable.".to_owned());
            return;
        };

        match load_document(library, &path, unix_now()) {
            Ok(document) => {
                self.current = Some(document);
                self.error = None;
            }
            Err(error) => self.error = Some(error),
        }

        self.refresh_recents();
    }
}

fn load_document(library: &Library, path: &Path, now: i64) -> Result<DocumentRecord, String> {
    let path = std::fs::canonicalize(path)
        .map_err(|error| format!("Cannot open {}: {error}", path.display()))?;

    let format = Format::from_path(&path)
        .ok_or_else(|| format!("Unsupported format: {}", path.display()))?;

    let bytes = std::fs::read(&path)
        .map_err(|error| format!("Cannot read {}: {error}", path.display()))?;

    let title = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("Untitled")
        .to_owned();

    library
        .open_document(&path, &content_hash(&bytes), format, &title, now)
        .map_err(|error| error.to_string())
}

fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs() as i64)
        .unwrap_or(0)
}

impl eframe::App for ReaderApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();

        if ctx.input(|input| input.key_pressed(egui::Key::Q)) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }

        if ctx.input(|input| input.key_pressed(egui::Key::F)) {
            self.fullscreen = !self.fullscreen;
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.fullscreen));
        }

        egui::Panel::top("menu_bar").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.menu_button("Menu", |ui| {
                    if ui.button("Open").clicked() {
                        self.open_dialog();
                        ui.close();
                    }
                    if ui.button("Recents").clicked() {
                        self.show_recents = true;
                        ui.close();
                    }
                    if ui.button("Settings").clicked() {
                        ui.close();
                    }
                    if ui.button("About").clicked() {
                        self.show_about = true;
                        ui.close();
                    }
                    if ui.button("Exit").clicked() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });
                ui.heading("listentomyhomework");
            });
        });

        egui::Panel::bottom("playbar").show(ui, |ui| {
            ui.horizontal(|ui| {
                let _ = ui.button("Prev");
                let _ = ui.button("Play");
                let _ = ui.button("Next");
                ui.menu_button("Voice", |ui| {
                    ui.label("Default blend");
                });
                ui.separator();
                ui.spacing_mut().slider_width = 120.0;
                ui.add(
                    egui::Slider::new(&mut self.volume, 0.0..=1.0)
                        .custom_formatter(|value, _| format!("{:.0}%", value * 100.0)),
                );
            });
        });

        egui::CentralPanel::default().show(ui, |ui| {
            if let Some(error) = &self.error {
                ui.colored_label(egui::Color32::RED, error);
                ui.separator();
            }

            if let Some(document) = &self.current {
                ui.heading(&document.title);
                ui.label(&document.path);
            } else if self.recents.is_empty() {
                ui.centered_and_justified(|ui| {
                    ui.label("Open a document to begin.");
                });
            } else {
                ui.heading("Recents");
                for document in self.recents.clone() {
                    if ui
                        .button(format!("{} — {}", document.title, document.path))
                        .clicked()
                    {
                        self.open_path(PathBuf::from(document.path));
                    }
                }
            }
        });

        if self.show_about {
            egui::Window::new("About")
                .open(&mut self.show_about)
                .show(&ctx, |ui| {
                    ui.label("listentomyhomework");
                    ui.label(env!("CARGO_PKG_VERSION"));
                });
        }

        if self.show_recents {
            let mut close = false;

            egui::Window::new("Recents").show(&ctx, |ui| {
                if self.recents.is_empty() {
                    ui.label("No recent documents.");
                }

                for document in self.recents.clone() {
                    if ui
                        .button(format!("{} — {}", document.title, document.path))
                        .clicked()
                    {
                        self.open_path(PathBuf::from(document.path));
                    }
                }

                if ui.button("Close").clicked() {
                    close = true;
                }
            });

            if close {
                self.show_recents = false;
            }
        }
    }
}
