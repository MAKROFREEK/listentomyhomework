use eframe::egui;

#[derive(Default)]
pub struct ReaderApp {
    fullscreen: bool,
    show_about: bool,
    volume: f32,
}

impl ReaderApp {
    pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        Self {
            volume: 1.0,
            ..Self::default()
        }
    }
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
                        ui.close();
                    }
                    if ui.button("Recents").clicked() {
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
            ui.centered_and_justified(|ui| {
                ui.label("Open a document to begin.");
            });
        });

        if self.show_about {
            egui::Window::new("About")
                .open(&mut self.show_about)
                .show(&ctx, |ui| {
                    ui.label("listentomyhomework");
                    ui.label(env!("CARGO_PKG_VERSION"));
                });
        }
    }
}
