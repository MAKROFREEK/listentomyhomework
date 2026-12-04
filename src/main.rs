use eframe::egui;
use listentomyhomework::app::ReaderApp;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1100.0, 800.0])
            .with_title("listentomyhomework"),
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };

    eframe::run_native(
        "listentomyhomework",
        options,
        Box::new(|cc| Ok(Box::new(ReaderApp::new(cc)))),
    )
}
