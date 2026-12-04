use std::time::Instant;

use eframe::egui;
use listentomyhomework::app::ReaderApp;

fn main() -> eframe::Result {
    // The benchmark clock starts at main entry. `LISTENTOMYHOMEWORK_STARTUP_TRACE`
    // makes the app print the first-frame time and exit.
    let startup = std::env::var_os("LISTENTOMYHOMEWORK_STARTUP_TRACE").map(|_| Instant::now());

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
        Box::new(move |cc| Ok(Box::new(ReaderApp::new_with_startup(cc, startup)))),
    )
}
