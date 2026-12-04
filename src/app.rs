use std::ops::Range;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use eframe::egui;

use crate::app_data::{AppData, content_hash};
use crate::document::{self, Document};
use crate::library::{DocumentRecord, Format, Library};
use crate::model_assets::{DownloadJob, MODEL_LICENSE, MODEL_LICENSE_URL, ModelStore, total_size};
use crate::reading::{ReadingState, word_ranges};

enum ScrollRequest {
    Offset(f32),
    Bottom,
}

struct OpenDocument {
    record: DocumentRecord,
    content: Option<Box<dyn Document>>,
}

struct ReadingInput {
    next: bool,
    previous: bool,
    word_forward: bool,
    word_back: bool,
    word_end: bool,
    first: bool,
    last: bool,
    half_down: bool,
    half_up: bool,
    zoom_in: bool,
    zoom_out: bool,
    reset_zoom: bool,
    zoom_delta: f32,
}

pub struct ReaderApp {
    fullscreen: bool,
    show_about: bool,
    show_recents: bool,
    show_models: bool,
    volume: f32,
    data: Option<AppData>,
    library: Option<Library>,
    model: Option<ModelStore>,
    download: Option<DownloadJob>,
    current: Option<OpenDocument>,
    reading: ReadingState,
    scroll_offset: f32,
    recents: Vec<DocumentRecord>,
    error: Option<String>,
}

impl Default for ReaderApp {
    fn default() -> Self {
        Self {
            fullscreen: false,
            show_about: false,
            show_recents: false,
            show_models: false,
            volume: 1.0,
            data: None,
            library: None,
            model: None,
            download: None,
            current: None,
            reading: ReadingState::default(),
            scroll_offset: 0.0,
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

        let database = data.root.join("library.db");
        let model = ModelStore::from_app_data(&data);
        self.show_models = !model.present();
        self.model = Some(model);
        self.data = Some(data);

        match Library::open(database) {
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
            Ok(record) => {
                self.error = None;
                let content = self.load_reading_document(&record);
                let count = content
                    .as_ref()
                    .map_or(0, |document| document.paragraphs().len());
                self.reading.open(count);
                self.scroll_offset = 0.0;
                self.current = Some(OpenDocument { record, content });
            }
            Err(error) => self.error = Some(error),
        }

        self.refresh_recents();
    }

    fn load_reading_document(&mut self, record: &DocumentRecord) -> Option<Box<dyn Document>> {
        if !matches!(record.format, Format::Txt | Format::Markdown) {
            return None;
        }

        let Some(data) = self.data.as_ref() else {
            self.error = Some("The app data directory is unavailable.".to_owned());
            return None;
        };

        match document::load(Path::new(&record.path), data) {
            Ok(document) => {
                self.error = None;
                Some(document)
            }
            Err(error) => {
                self.error = Some(error.to_string());
                None
            }
        }
    }

    fn paragraph_count(&self) -> usize {
        self.current
            .as_ref()
            .and_then(|open| open.content.as_ref())
            .map_or(0, |document| document.paragraphs().len())
    }

    fn current_paragraph(&self) -> Option<&str> {
        let document = self.current.as_ref()?.content.as_ref()?;
        let cursor = self.reading.browse_cursor()?;
        document
            .paragraphs()
            .get(cursor)
            .map(|paragraph| paragraph.as_str())
    }

    fn reading_view(&mut self, ui: &mut egui::Ui) {
        let count = self.paragraph_count();
        let scroll_request = self.handle_reading_input(ui, count);
        let Some(document) = self.current.as_ref().and_then(|open| open.content.as_ref()) else {
            return;
        };

        let paragraphs = document.paragraphs();
        let browse_cursor = self.reading.browse_cursor();
        let word_cursor = self.reading.word_cursor();
        let font_size = self.reading.font_size();
        let mut scroll = egui::ScrollArea::vertical()
            .id_salt("reading_view")
            .auto_shrink([false, false]);

        let go_bottom = matches!(scroll_request, Some(ScrollRequest::Bottom));
        if let Some(ScrollRequest::Offset(offset)) = scroll_request {
            scroll = scroll.vertical_scroll_offset(offset);
        }

        let output = scroll.show(ui, |ui| {
            ui.add_space(16.0);

            for (index, paragraph) in paragraphs.iter().enumerate() {
                let selected = browse_cursor == Some(index);
                let word_range = selected
                    .then_some(word_cursor)
                    .flatten()
                    .and_then(|word| word_ranges(paragraph).get(word).cloned());
                let accent = ui.visuals().selection.stroke.color;
                let frame = if selected && word_range.is_none() {
                    egui::Frame::NONE
                        .inner_margin(6)
                        .stroke(egui::Stroke::new(2.0, accent))
                } else {
                    egui::Frame::NONE.inner_margin(6)
                };

                let response = frame
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        let text_color = ui.visuals().text_color();
                        let galley = ui.painter().layout(
                            paragraph.clone(),
                            egui::FontId::proportional(font_size),
                            text_color,
                            ui.available_width(),
                        );
                        let size = egui::vec2(ui.available_width(), galley.size().y);
                        let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
                        ui.painter().galley(rect.min, galley.clone(), text_color);

                        if let Some(range) = word_range
                            && let Some(outline) = word_outline(&galley, rect.min, range)
                        {
                            ui.painter().rect_stroke(
                                outline.expand(2.0),
                                0,
                                egui::Stroke::new(1.5, accent),
                                egui::StrokeKind::Inside,
                            );
                        }

                        response
                    })
                    .inner;

                if go_bottom && index + 1 == paragraphs.len() {
                    response.scroll_to_me(Some(egui::Align::BOTTOM));
                }

                ui.add_space(8.0);
            }

            ui.add_space(16.0);
        });

        self.scroll_offset = output.state.unclamped_offset().y;
    }

    fn handle_reading_input(&mut self, ui: &egui::Ui, count: usize) -> Option<ScrollRequest> {
        let input = ReadingInput::read(ui.ctx());
        let page_height = ui.available_height();

        if input.next {
            self.reading.move_browse_cursor(1, count);
        }
        if input.previous {
            self.reading.move_browse_cursor(-1, count);
        }

        let word_count = self
            .current_paragraph()
            .map_or(0, |paragraph| word_ranges(paragraph).len());

        if input.word_forward {
            self.reading.move_word_forward(word_count);
        }
        if input.word_back {
            self.reading.move_word_back(word_count);
        }
        if input.word_end {
            self.reading.move_word_end(word_count);
        }

        if input.zoom_in {
            self.reading.zoom_in();
        }
        if input.zoom_out {
            self.reading.zoom_out();
        }
        if input.reset_zoom {
            self.reading.reset_zoom();
        }
        if (input.zoom_delta - 1.0).abs() > f32::EPSILON {
            self.reading.zoom_by(input.zoom_delta);
        }

        if input.first {
            self.reading.move_to_first(count);
            return Some(ScrollRequest::Offset(0.0));
        }
        if input.last {
            self.reading.move_to_last(count);
            return Some(ScrollRequest::Bottom);
        }

        if input.half_down || input.half_up {
            let delta = page_height * 0.5 * if input.half_down { 1.0 } else { -1.0 };
            return Some(ScrollRequest::Offset((self.scroll_offset + delta).max(0.0)));
        }

        None
    }
}

impl ReadingInput {
    fn read(context: &egui::Context) -> Self {
        context.input(|input| {
            let plain = plain_key(input);
            let plus = input.key_pressed(egui::Key::Plus)
                || (input.key_pressed(egui::Key::Equals) && input.modifiers.shift);

            Self {
                next: input.key_pressed(egui::Key::J) && plain,
                previous: input.key_pressed(egui::Key::K) && plain,
                word_forward: input.key_pressed(egui::Key::W) && plain,
                word_back: input.key_pressed(egui::Key::B) && plain,
                word_end: input.key_pressed(egui::Key::E) && plain,
                first: input.key_pressed(egui::Key::G) && plain && !input.modifiers.shift,
                last: input.key_pressed(egui::Key::G) && input.modifiers.shift,
                half_down: input.modifiers.command && input.key_pressed(egui::Key::D),
                half_up: input.modifiers.command && input.key_pressed(egui::Key::U),
                zoom_in: plus && plain,
                zoom_out: input.key_pressed(egui::Key::Minus) && plain,
                reset_zoom: input.key_pressed(egui::Key::Num0) && plain,
                zoom_delta: input.zoom_delta(),
            }
        })
    }
}

fn plain_key(input: &egui::InputState) -> bool {
    !input.modifiers.command && !input.modifiers.ctrl
}

fn word_outline(
    galley: &egui::Galley,
    origin: egui::Pos2,
    range: Range<usize>,
) -> Option<egui::Rect> {
    let start = galley
        .pos_from_cursor(egui::text::CCursor::new(range.start))
        .translate(origin.to_vec2());
    let end = galley
        .pos_from_cursor(egui::text::CCursor::new(range.end))
        .translate(origin.to_vec2());

    (range.start < range.end).then(|| start.union(end))
}

fn load_document(library: &Library, path: &Path, now: i64) -> Result<DocumentRecord, String> {
    let path = std::fs::canonicalize(path)
        .map_err(|error| format!("Cannot open {}: {error}", path.display()))?;

    let format = Format::from_path(&path)
        .ok_or_else(|| format!("Unsupported format: {}", path.display()))?;

    let bytes =
        std::fs::read(&path).map_err(|error| format!("Cannot read {}: {error}", path.display()))?;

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

        if ctx.input(|input| input.key_pressed(egui::Key::T) && plain_key(input)) {
            self.reading.toggle_theme();
        }

        ctx.set_visuals(if self.reading.is_dark() {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        });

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
                        self.show_models = true;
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

            if self
                .current
                .as_ref()
                .is_some_and(|open| open.content.is_some())
            {
                self.reading_view(ui);
            } else if let Some(open) = &self.current {
                ui.heading(&open.record.title);
                ui.label(&open.record.path);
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

        self.model_window(&ctx);
    }
}

impl ReaderApp {
    fn model_window(&mut self, ctx: &egui::Context) {
        if !self.show_models {
            return;
        }

        let mut open = true;
        let mut start = false;
        let mut close = false;
        let store = self.model.clone();
        let job = self.download.as_ref().map(|download| download.state());
        let running = self
            .download
            .as_ref()
            .is_some_and(|download| download.running());

        egui::Window::new("Kokoro model and voices")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.set_min_width(440.0);

                let Some(store) = &store else {
                    ui.label("The app data directory is unavailable.");
                    return;
                };

                if store.present() && !running {
                    ui.label("Kokoro model and voice assets are ready.");
                    ui.label(format!("License: {MODEL_LICENSE}"));
                    ui.hyperlink_to("License and provenance", MODEL_LICENSE_URL);
                    if ui.button("Close").clicked() {
                        close = true;
                    }
                    return;
                }

                ui.label("Kokoro-82M ONNX (duration export) and the eight default voice packs.");
                ui.hyperlink_to(format!("License: {MODEL_LICENSE}"), MODEL_LICENSE_URL);
                ui.label(format!(
                    "Download size: {} (model {}, voices {})",
                    megabytes(total_size()),
                    megabytes(crate::model_assets::MODEL.size),
                    megabytes(total_size() - crate::model_assets::MODEL.size),
                ));
                ui.label("Nothing downloads until you choose Download.");

                if let Some(job) = &job {
                    let progress = &job.progress;
                    let fraction = if progress.overall_total == 0 {
                        0.0
                    } else {
                        progress.overall_bytes as f32 / progress.overall_total as f32
                    };
                    ui.add(
                        egui::ProgressBar::new(fraction)
                            .show_percentage()
                            .text(format!(
                                "{} of {}",
                                megabytes(progress.overall_bytes),
                                megabytes(if progress.overall_total == 0 {
                                    total_size()
                                } else {
                                    progress.overall_total
                                })
                            )),
                    );

                    if job.running {
                        ui.label(format!("Downloading {}", progress.asset));
                    }
                    if let Some(error) = &job.error {
                        ui.colored_label(egui::Color32::RED, error);
                    } else if job.finished {
                        ui.label("Downloaded files verified against their pinned SHA-256.");
                    }
                }

                if !running {
                    let label = if job.is_some() && job.as_ref().is_some_and(|job| job.finished) {
                        "Download again"
                    } else {
                        "Download"
                    };
                    if ui.button(label).clicked() {
                        start = true;
                    }
                }
            });

        if start && let Some(store) = &self.model {
            self.download = Some(DownloadJob::start(store.clone()));
        }

        if running {
            ctx.request_repaint_after(Duration::from_millis(100));
        }

        self.show_models = open && !close;
    }
}

fn megabytes(bytes: u64) -> String {
    format!("{:.1} MB", bytes as f64 / 1_000_000.0)
}
