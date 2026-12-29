use std::collections::HashMap;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use eframe::egui;

use crate::about;
use crate::app_data::{AppData, content_hash};
use crate::audio_cache::AudioCache;
use crate::audio_output::AudioOutput;
use crate::bookmark::{self, BookmarkAnchor, BookmarkState, ResolvedBookmark};
use crate::chapters::{Chapter, ChapterTarget};
use crate::document::{self, Document};
use crate::epub_blocks::{BlockKind, InlineSpan};
use crate::epub_reader::{EpubBlock, EpubReaderDocument};
use crate::highlights::{HighlightPalette, HighlightSettings};
use crate::keymap::{Action, Binding, Capture, Keymap, capture_binding};
use crate::library::{BookmarkRow, DocumentRecord, Format, Library};
use crate::loading::Loading;
use crate::model_assets::{DownloadJob, MODEL_LICENSE, MODEL_LICENSE_URL, ModelStore, total_size};
use crate::pdf::PdfBox;
use crate::pdf_layout::PdfCharSource;
use crate::pdf_reader::{PdfReaderDocument, ReaderPage};
use crate::perf::{PerfAction, PerfRun};
use crate::playback::PlaybackPosition;
use crate::playback_session::{PlaybackBlock, PlaybackPlayer, StartTarget};
use crate::pronunciation::{ParseError, PronunciationMap};
use crate::reading::{ReadingState, word_ranges};
use crate::search::SearchState;
use crate::selection::{TextPosition, TextSelection};
use crate::tts;
use crate::tts_worker::{KokoroSynthesizer, TtsWorker};
use crate::voice::{AVAILABLE_VOICES, DEFAULT_VOICE_BLEND, VoiceMix};

const PLAYBACK_REPAINT: Duration = Duration::from_millis(16);
/// Ordinary starts hide the spinner for this long, so cached blocks do not
/// flash a one-frame spinner.
const START_SPINNER_DELAY: Duration = Duration::from_millis(150);
/// Minimum time from the start request before a shown spinner may disappear.
const START_SPINNER_MIN: Duration = Duration::from_millis(250);
/// UI work per frame for a full PDF extraction. At least one page always
/// completes, so a slow page still makes progress.
const PDF_EXTRACT_BUDGET: Duration = Duration::from_millis(8);
const SEEK_SECONDS: f64 = 10.0;
const SPEED_STEP_PERCENT: i16 = 25;
const SPEED_MIN_PERCENT: u16 = 50;
const SPEED_MAX_PERCENT: u16 = 200;
const PERF_SCROLL_STEP: f32 = 32.0;
const PARAGRAPH_GAP: f32 = 8.0;
const PDF_PAGE_GAP: f32 = 44.0;
const READING_PADDING: f32 = 16.0;
const PARAGRAPH_MARGIN: f32 = 6.0;
const EPUB_IMAGE_HEIGHT: f32 = 64.0;
const EPUB_RULE_HEIGHT: f32 = 9.0;
const READER_LINE_HEIGHT: f32 = 1.55;
const PAGE_PADDING_Y: f32 = 56.0;
const TRANSPORT_HEIGHT: f32 = 64.0;
const TOP_BAR_HEIGHT: f32 = 38.0;
const SIDEBAR_WIDTH: f32 = 220.0;
const SIDEBAR_ROW_HEIGHT: f32 = 26.0;
const TRANSPORT_MARGIN: f32 = 24.0;
const TRANSPORT_ICON_SPACING: f32 = 58.0;
const TRANSPORT_NARROW_ICON_SPACING: f32 = 44.0;
const TRANSPORT_VOLUME_WIDTH: f32 = 160.0;
const TRANSPORT_NARROW_VOLUME_WIDTH: f32 = 96.0;
const TRANSPORT_VOLUME_GAP: f32 = 20.0;
const TRANSPORT_TRACK_HEIGHT: f32 = 8.0;
const TRANSPORT_TRACK_TOP: f32 = 20.0;
const TRANSPORT_ICON_CENTER_Y: f32 = 46.0;
const TRANSPORT_TIME_CENTER_Y: f32 = 10.0;
const SEARCH_STRIP_WIDTH: f32 = 420.0;
const SEARCH_STRIP_HEIGHT: f32 = 88.0;
const SEARCH_STRIP_MARGIN: f32 = 16.0;
const SEARCH_STRIP_GAP: f32 = 12.0;
const SURROUND: egui::Color32 = egui::Color32::from_rgb(0x11, 0x11, 0x11);
const CHROME: egui::Color32 = egui::Color32::from_rgb(0x17, 0x17, 0x17);
const CHROME_TEXT: egui::Color32 = egui::Color32::from_rgb(0xc8, 0xc8, 0xc8);
const CHROME_WEAK: egui::Color32 = egui::Color32::from_rgb(0x80, 0x80, 0x80);
const READER_SERIF: &str = "reader-serif";
const READER_SERIF_BOLD: &str = "reader-serif-bold";
const SPEECH_CHARS_PER_SECOND: f64 = 13.75;

enum ScrollRequest {
    Offset(f32),
    Bottom,
}

fn digit_from_key(key: egui::Key) -> Option<char> {
    match key {
        egui::Key::Num0 => Some('0'),
        egui::Key::Num1 => Some('1'),
        egui::Key::Num2 => Some('2'),
        egui::Key::Num3 => Some('3'),
        egui::Key::Num4 => Some('4'),
        egui::Key::Num5 => Some('5'),
        egui::Key::Num6 => Some('6'),
        egui::Key::Num7 => Some('7'),
        egui::Key::Num8 => Some('8'),
        egui::Key::Num9 => Some('9'),
        _ => None,
    }
}

fn page_scroll_offset(offsets: &[f32], page: usize) -> Option<f32> {
    offsets
        .get(page)
        .map(|&top| (top + READING_PADDING + PAGE_PADDING_Y).max(0.0))
}

#[derive(Clone, Copy)]
struct PageStyle {
    fill: egui::Color32,
    text: egui::Color32,
    weak: egui::Color32,
    rule: egui::Color32,
    code_bg: egui::Color32,
    quote_bg: egui::Color32,
}

fn install_reader_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    for (name, bytes) in [
        (
            READER_SERIF,
            include_bytes!("../assets/fonts/LiberationSerif-Regular.ttf").as_slice(),
        ),
        (
            READER_SERIF_BOLD,
            include_bytes!("../assets/fonts/LiberationSerif-Bold.ttf").as_slice(),
        ),
        (
            "reader-serif-italic",
            include_bytes!("../assets/fonts/LiberationSerif-Italic.ttf").as_slice(),
        ),
        (
            "reader-serif-bold-italic",
            include_bytes!("../assets/fonts/LiberationSerif-BoldItalic.ttf").as_slice(),
        ),
    ] {
        fonts
            .font_data
            .insert(name.to_owned(), egui::FontData::from_static(bytes).into());
    }
    fonts.families.insert(
        egui::FontFamily::Name(READER_SERIF.into()),
        vec![READER_SERIF.to_owned(), "reader-serif-italic".to_owned()],
    );
    fonts.families.insert(
        egui::FontFamily::Name(READER_SERIF_BOLD.into()),
        vec![
            READER_SERIF_BOLD.to_owned(),
            "reader-serif-bold-italic".to_owned(),
        ],
    );
    ctx.set_fonts(fonts);
}

fn reader_font(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Name(READER_SERIF.into()))
}

fn reader_bold_font(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Name(READER_SERIF_BOLD.into()))
}

/// Paper and ink for the dark reader theme. PDF page rasters are remapped into
/// this range, so an inverted page blends with the page card instead of sitting
/// on it as a black rectangle, and its ink matches the dark reader text colour.
const DARK_PAGE_BG: [u8; 3] = [0x1c, 0x1c, 0x1c];
const DARK_PAGE_INK: [u8; 3] = [0xe8, 0xe3, 0xd9];

/// Turns a light PDF raster into a dark-theme one. Luma is inverted and every
/// channel is scaled by the same factor, so hues survive while paper becomes
/// [`DARK_PAGE_BG`] and ink becomes [`DARK_PAGE_INK`]. Alpha is left alone so
/// scanned pages and page-transparency stay intact. Integer only: about 10 ms
/// for a 4.5 Mpx page.
fn remap_page_to_dark(rgba: &mut [u8]) {
    let mut scale = [0u32; 256];
    for luma in 1..256u32 {
        scale[luma as usize] = (255 - luma) * 65_536 / luma;
    }
    let range = [
        DARK_PAGE_INK[0] - DARK_PAGE_BG[0],
        DARK_PAGE_INK[1] - DARK_PAGE_BG[1],
        DARK_PAGE_INK[2] - DARK_PAGE_BG[2],
    ];

    // Pure black ink has no luma to scale by; the whole pixel is ink.
    let (pixels, _) = rgba.as_chunks_mut::<4>();
    for pixel in pixels {
        let luma = ((77 * u32::from(pixel[0])
            + 150 * u32::from(pixel[1])
            + 29 * u32::from(pixel[2]))
            >> 8) as usize;
        if luma == 0 {
            pixel[0..3].copy_from_slice(&DARK_PAGE_INK);
            continue;
        }
        let factor = scale[luma];
        for channel in 0..3 {
            let scaled =
                ((u32::from(pixel[channel]) * factor) >> 16).min(u32::from(range[channel]));
            pixel[channel] = DARK_PAGE_BG[channel] + scaled as u8;
        }
    }
}

fn page_style(dark: bool) -> PageStyle {
    if dark {
        PageStyle {
            fill: egui::Color32::from_rgb(DARK_PAGE_BG[0], DARK_PAGE_BG[1], DARK_PAGE_BG[2]),
            text: egui::Color32::from_rgb(DARK_PAGE_INK[0], DARK_PAGE_INK[1], DARK_PAGE_INK[2]),
            weak: egui::Color32::from_rgb(0x9a, 0x96, 0x8f),
            rule: egui::Color32::from_rgb(0x3a, 0x3a, 0x3a),
            code_bg: egui::Color32::from_rgb(0x26, 0x26, 0x26),
            quote_bg: egui::Color32::from_rgb(0x22, 0x22, 0x22),
        }
    } else {
        PageStyle {
            fill: egui::Color32::WHITE,
            text: egui::Color32::from_rgb(0x20, 0x20, 0x20),
            weak: egui::Color32::from_rgb(0x60, 0x60, 0x60),
            rule: egui::Color32::from_rgb(0xbb, 0xbb, 0xbb),
            code_bg: egui::Color32::from_rgb(0xf1, 0xf1, 0xf1),
            quote_bg: egui::Color32::from_rgb(0xf6, 0xf6, 0xf6),
        }
    }
}

/// Widths for the centred page card and its text measure. The card is a little
/// wider than the reference text column so PDF pages keep their own margins.
fn page_geometry(available: f32) -> (f32, f32) {
    let card = (available * 0.80).min(available - 48.0).max(280.0);
    let measure = (available * 0.72).min(card - 48.0).max(200.0);
    (card, measure)
}

fn chapter_title_at(chapters: &[Chapter], cursor: Option<usize>) -> Option<&str> {
    let cursor = cursor?;
    chapters
        .iter()
        .rev()
        .find(|chapter| match chapter.target {
            ChapterTarget::Paragraph(paragraph) => paragraph <= cursor,
            ChapterTarget::PdfPage(_) => false,
        })
        .map(|chapter| chapter.title.as_str())
}

fn chapter_targets_paragraph(chapters: &[Chapter], paragraph: usize) -> bool {
    chapters
        .iter()
        .any(|chapter| chapter.target == ChapterTarget::Paragraph(paragraph))
}

fn paint_page_header(
    painter: &egui::Painter,
    card: egui::Rect,
    header: &str,
    style: PageStyle,
    font_size: f32,
) {
    let inset = 48.0;
    let left = card.left() + inset;
    let right = card.right() - inset;
    let size = (font_size * 0.82).max(11.0);
    painter.text(
        egui::pos2(left, card.top() + 16.0),
        egui::Align2::LEFT_TOP,
        header,
        egui::FontId::monospace(size),
        style.weak,
    );
    let rule_y = card.top() + 44.0;
    painter.line_segment(
        [egui::pos2(left, rule_y), egui::pos2(right, rule_y)],
        egui::Stroke::new(1.0, style.rule),
    );
    painter.line_segment(
        [
            egui::pos2(left, card.bottom() - 28.0),
            egui::pos2(right, card.bottom() - 28.0),
        ],
        egui::Stroke::new(1.0, style.rule),
    );
}

fn paint_pdf_page_header(
    painter: &egui::Painter,
    page_rect: egui::Rect,
    page_index: usize,
    style: PageStyle,
) {
    if page_rect.height() < 80.0 {
        return;
    }
    let inset = 48.0;
    let left = page_rect.left() + inset;
    let right = page_rect.right() - inset;
    painter.text(
        egui::pos2(left, page_rect.top() + 16.0),
        egui::Align2::LEFT_TOP,
        format!("Page {}", page_index + 1),
        egui::FontId::monospace(13.0),
        style.weak,
    );
    let rule_y = page_rect.top() + 44.0;
    painter.line_segment(
        [egui::pos2(left, rule_y), egui::pos2(right, rule_y)],
        egui::Stroke::new(1.0, style.rule),
    );
}

fn paint_page_break(
    painter: &egui::Painter,
    y: f32,
    center_x: f32,
    page_number: usize,
    style: PageStyle,
) {
    painter.text(
        egui::pos2(center_x, y),
        egui::Align2::CENTER_CENTER,
        format!("page_{page_number}"),
        egui::FontId::monospace(12.0),
        style.weak,
    );
    let gap = 46.0;
    painter.line_segment(
        [
            egui::pos2(center_x - 240.0, y),
            egui::pos2(center_x - gap, y),
        ],
        egui::Stroke::new(1.0, style.rule),
    );
    painter.line_segment(
        [
            egui::pos2(center_x + gap, y),
            egui::pos2(center_x + 240.0, y),
        ],
        egui::Stroke::new(1.0, style.rule),
    );
}

fn reader_text_job(
    text: &str,
    size: f32,
    color: egui::Color32,
    wrap_width: f32,
    bold: bool,
) -> egui::text::LayoutJob {
    let font_id = if bold {
        reader_bold_font(size)
    } else {
        reader_font(size)
    };
    let mut job = egui::text::LayoutJob::single_section(
        text.to_owned(),
        egui::TextFormat {
            font_id,
            color,
            line_height: Some(size * READER_LINE_HEIGHT),
            ..Default::default()
        },
    );
    job.wrap.max_width = wrap_width;
    job
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LineEdge {
    Start,
    End,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LicenseView {
    Application,
    ThirdParty,
    Model,
    Pdfium,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SettingsTab {
    Keybinds,
    Help,
    Playback,
    Pronunciation,
    Highlights,
    Model,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum ChapterPosition {
    Paragraph(usize),
    PdfPage(usize),
}

/// A target the reading view should bring to the centre. `range` is a
/// character range inside the paragraph; `None` centres the paragraph itself.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Reveal {
    paragraph: usize,
    range: Option<Range<usize>>,
}

struct OpenDocument {
    record: DocumentRecord,
    content: Option<Box<dyn Document>>,
}

/// A background EPUB parse. The old document stays current until this lands.
struct PendingDocument {
    generation: u64,
    now: i64,
}

/// An EPUB parsed off the UI thread, with the bytes hash needed for its record.
struct LoadedEpub {
    path: PathBuf,
    content_hash: String,
    document: EpubReaderDocument,
}

/// A player built off the UI thread, plus everything the pending start needs.
struct PendingPlayback {
    generation: u64,
    target: StartTarget,
    schedule: Vec<PlaybackBlock>,
    content_hash: String,
    threads: usize,
}

/// Tracks the ordinary-start spinner. It first appears after
/// `START_SPINNER_DELAY` and stays visible for `START_SPINNER_MIN`.
struct PlaybackSpin {
    since: Instant,
    shown_since: Option<Instant>,
}

/// A full PDF extraction that resumes one user action when it finishes.
#[derive(Clone, Copy)]
enum PendingPdfAction {
    Play(StartTarget),
    Search,
    Bookmarks,
}

struct TransportInput {
    play_pause: bool,
    restart: bool,
    seek_back: bool,
    seek_forward: bool,
    clear_cursor: bool,
    slower: bool,
    faster: bool,
}

struct ReadingInput {
    next: bool,
    previous: bool,
    previous_chapter: bool,
    next_chapter: bool,
    word_forward: bool,
    word_back: bool,
    word_end: bool,
    first: bool,
    last: bool,
    half_down: bool,
    half_up: bool,
    line_start: bool,
    line_end: bool,
    zoom_in: bool,
    zoom_out: bool,
    reset_zoom: bool,
    zoom_delta: f32,
}

pub struct ReaderApp {
    fullscreen: bool,
    show_about: bool,
    show_licenses: bool,
    license_view: LicenseView,
    show_settings: bool,
    settings_tab: SettingsTab,
    show_chapters: bool,
    popups: PopupPlacements,
    capturing: Option<Action>,
    text_focus_last_frame: bool,
    keybind_error: Option<String>,
    keys_blocked: bool,
    keymap: Keymap,
    volume: f32,
    /// Last volume above zero, for the speaker icon to restore.
    last_volume: f32,
    speed_percent: u16,
    /// Slider position in Settings. Applied only by the Apply button, so a
    /// drag changes nothing until then. `None` while Settings is closed.
    settings_speed_percent: Option<u16>,
    voice: String,
    voice_blend_input: String,
    /// Parsed name overrides. Empty when the setting is missing or invalid.
    pronunciations: PronunciationMap,
    /// Stored editor text; also the baseline for the Save-enabled check.
    pronunciation_text: String,
    /// Editor draft while Settings is open. Discarded when Settings closes.
    settings_pronunciation: Option<String>,
    /// Inline editor errors; cleared only by a successful save.
    pronunciation_error: Option<String>,
    highlight: HighlightSettings,
    inference_threads: Option<usize>,
    active_threads: Option<usize>,
    data: Option<AppData>,
    library: Option<Library>,
    model: Option<ModelStore>,
    download: Option<DownloadJob>,
    current: Option<OpenDocument>,
    reading: ReadingState,
    player: Option<PlaybackPlayer>,
    loading_document: Loading<LoadedEpub>,
    pending_document: Option<PendingDocument>,
    loading_player: Loading<PlaybackPlayer>,
    pending_playback: Option<PendingPlayback>,
    playback_spin: Option<PlaybackSpin>,
    pending_pdf: Option<PendingPdfAction>,
    scroll_offset: f32,
    follow_direction: i8,
    follow_suspended: bool,
    /// True while the viewport should track the spoken word. Manual reading
    /// actions turn it off; starting playback and `Z` turn it on.
    audio_follow: bool,
    reveal: Option<Reveal>,
    contents_active: Option<usize>,
    line_edge: Option<LineEdge>,
    recents: Vec<DocumentRecord>,
    bookmarks: Vec<BookmarkRow>,
    bookmark_resolutions: Vec<ResolvedBookmark>,
    bookmarks_resolved_all: bool,
    show_bookmarks: bool,
    selection: Option<TextSelection>,
    search: SearchState,
    search_focus: bool,
    relink: Option<DocumentRecord>,
    relink_error: Option<String>,
    error: Option<String>,
    notice: Option<String>,
    pending_count: String,
    count_notice: Option<String>,
    pdf_reveal_page: Option<usize>,
    pdf_page_override: Option<usize>,
    startup: Option<Instant>,
    startup_logged: bool,
    perf: Option<PerfRun>,
    perf_scroll: Option<f32>,
    paragraph_heights: Vec<f32>,
    layout_font_size: f32,
    layout_width: f32,
    epub_block_heights: Vec<f32>,
    epub_layout_font_size: f32,
    epub_layout_width: f32,
    pdf_textures: HashMap<usize, egui::TextureHandle>,
    pdf_texture_width: f32,
    window_title: Option<String>,
}

impl Default for ReaderApp {
    fn default() -> Self {
        Self {
            fullscreen: false,
            show_about: false,
            show_licenses: false,
            license_view: LicenseView::Application,
            show_settings: false,
            settings_tab: SettingsTab::Model,
            show_chapters: false,
            popups: PopupPlacements::default(),
            capturing: None,
            text_focus_last_frame: false,
            keybind_error: None,
            keys_blocked: false,
            keymap: Keymap::default(),
            volume: 1.0,
            last_volume: 1.0,
            speed_percent: 100,
            settings_speed_percent: None,
            voice: DEFAULT_VOICE_BLEND.to_owned(),
            voice_blend_input: String::new(),
            pronunciations: PronunciationMap::default(),
            pronunciation_text: String::new(),
            settings_pronunciation: None,
            pronunciation_error: None,
            highlight: HighlightSettings::default(),
            inference_threads: None,
            active_threads: None,
            data: None,
            library: None,
            model: None,
            download: None,
            current: None,
            reading: ReadingState::default(),
            player: None,
            loading_document: Loading::default(),
            pending_document: None,
            loading_player: Loading::default(),
            pending_playback: None,
            playback_spin: None,
            pending_pdf: None,
            scroll_offset: 0.0,
            follow_direction: 0,
            follow_suspended: false,
            audio_follow: true,
            reveal: None,
            contents_active: None,
            line_edge: None,
            recents: Vec::new(),
            bookmarks: Vec::new(),
            bookmark_resolutions: Vec::new(),
            bookmarks_resolved_all: false,
            show_bookmarks: false,
            selection: None,
            search: SearchState::default(),
            search_focus: false,
            relink: None,
            relink_error: None,
            error: None,
            notice: None,
            pending_count: String::new(),
            count_notice: None,
            pdf_reveal_page: None,
            pdf_page_override: None,
            startup: None,
            startup_logged: false,
            perf: None,
            perf_scroll: None,
            paragraph_heights: Vec::new(),
            layout_font_size: 0.0,
            layout_width: 0.0,
            epub_block_heights: Vec::new(),
            epub_layout_font_size: 0.0,
            epub_layout_width: 0.0,
            pdf_textures: HashMap::new(),
            pdf_texture_width: 0.0,
            window_title: None,
        }
    }
}

impl ReaderApp {
    pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        Self::new_with_startup(_cc, None)
    }

    /// `startup` is set only by the startup benchmark. The first frame then
    /// records its elapsed time and closes the window so the run is scriptable.
    pub fn new_with_startup(cc: &eframe::CreationContext<'_>, startup: Option<Instant>) -> Self {
        install_reader_fonts(&cc.egui_ctx);
        // Zoom belongs to the reading content. egui's global UI zoom would
        // scale the chrome and transport bars, so keep it off and route
        // Ctrl+wheel / zoom keys through `ReadingState::zoom_by`.
        cc.egui_ctx
            .options_mut(|options| options.zoom_with_keyboard = false);
        let mut app = Self {
            startup,
            ..Self::default()
        };
        app.start_library();

        if let Some(perf) = PerfRun::from_env() {
            let document = perf.document().to_owned();
            app.perf = Some(perf);
            app.open_path(document);
        }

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
        if !model.present() {
            self.show_settings = true;
            self.settings_tab = SettingsTab::Model;
        }
        self.model = Some(model);
        self.data = Some(data);

        match Library::open(database) {
            Ok(library) => {
                match library.inference_threads() {
                    Ok(threads) => self.inference_threads = threads,
                    Err(error) => {
                        self.error = Some(format!("Cannot read settings: {error}"));
                    }
                }
                let migrate_highlight = self.load_preferences(&library);
                self.library = Some(library);
                if let Some(library) = self.library.as_ref() {
                    match library.keybinds() {
                        Ok(entries) => self.keymap = Keymap::from_entries(entries),
                        Err(error) => {
                            self.error = Some(format!("Cannot read keybindings: {error}"));
                        }
                    }
                }
                if migrate_highlight {
                    self.save_preferences();
                }
                self.refresh_recents();
            }
            Err(error) => self.error = Some(format!("Cannot open the library: {error}")),
        }
    }

    fn save_keymap(&mut self) {
        let Some(library) = self.library.as_ref() else {
            return;
        };
        if let Err(error) = library.set_keybinds(&self.keymap.entries()) {
            self.error = Some(format!("Cannot save keybindings: {error}"));
        }
    }

    fn load_preferences(&mut self, library: &Library) -> bool {
        match library.setting(crate::library::VOICE_KEY) {
            Ok(Some(voice)) => {
                if VoiceMix::parse(&voice).is_ok() {
                    self.voice = voice;
                }
            }
            Ok(None) => {}
            Err(error) => self.error = Some(format!("Cannot read settings: {error}")),
        }
        match library.setting(crate::library::SPEED_KEY) {
            Ok(Some(speed)) => {
                if let Ok(speed) = speed.parse::<u16>()
                    && (SPEED_MIN_PERCENT..=SPEED_MAX_PERCENT).contains(&speed)
                {
                    self.speed_percent = speed;
                }
            }
            Ok(None) => {}
            Err(error) => self.error = Some(format!("Cannot read settings: {error}")),
        }
        match library.pronunciations() {
            Ok(Some(text)) => match PronunciationMap::parse(&text) {
                Ok((map, normalized)) => {
                    self.pronunciations = map;
                    self.pronunciation_text = normalized;
                }
                Err(errors) => {
                    self.pronunciation_text = text;
                    self.pronunciation_error = Some(join_parse_errors(&errors));
                    let first = errors.first().map_or_else(String::new, ToString::to_string);
                    self.error = Some(format!(
                        "Pronunciation map is invalid; names fall back to spelling. {first}"
                    ));
                }
            },
            Ok(None) => {}
            Err(error) => self.error = Some(format!("Cannot read settings: {error}")),
        }
        match library.setting(crate::library::VOLUME_KEY) {
            Ok(Some(volume)) => {
                if let Ok(volume) = volume.parse::<f32>() {
                    self.volume = volume.clamp(0.0, 1.0);
                    if self.volume > 0.0 {
                        self.last_volume = self.volume;
                    }
                }
            }
            Ok(None) => {}
            Err(error) => self.error = Some(format!("Cannot read settings: {error}")),
        }
        let mut entries = Vec::new();
        for key in [
            HighlightSettings::PALETTE_KEY,
            HighlightSettings::PARAGRAPH_KEY,
            HighlightSettings::WORD_KEY,
            HighlightSettings::CURSOR_KEY,
            HighlightSettings::OPACITY_KEY,
        ] {
            match library.setting(key) {
                Ok(Some(value)) => entries.push((key.to_owned(), value)),
                Ok(None) => {}
                Err(error) => self.error = Some(format!("Cannot read settings: {error}")),
            }
        }
        let has_palette = entries
            .iter()
            .any(|(key, _)| key == HighlightSettings::PALETTE_KEY);
        let has_legacy = entries.iter().any(|(key, _)| {
            matches!(
                key.as_str(),
                HighlightSettings::PARAGRAPH_KEY
                    | HighlightSettings::WORD_KEY
                    | HighlightSettings::CURSOR_KEY
            )
        });
        self.highlight = HighlightSettings::from_entries(&entries);
        !has_palette && has_legacy
    }

    fn save_preferences(&mut self) {
        let Some(library) = self.library.as_ref() else {
            return;
        };
        let mut entries = vec![
            (crate::library::VOICE_KEY.to_owned(), self.voice.clone()),
            (
                crate::library::SPEED_KEY.to_owned(),
                self.speed_percent.to_string(),
            ),
            (
                crate::library::VOLUME_KEY.to_owned(),
                self.volume.to_string(),
            ),
        ];
        entries.extend(self.highlight.entries());
        for (key, value) in entries {
            if let Err(error) = library.set_setting(&key, &value) {
                self.error = Some(format!("Cannot save settings: {error}"));
                return;
            }
        }
    }

    fn reload_bookmarks(&mut self) {
        let Some(library) = self.library.as_ref() else {
            return;
        };
        let Some(document_id) = self.current.as_ref().map(|open| open.record.id) else {
            self.bookmarks.clear();
            self.bookmark_resolutions.clear();
            return;
        };
        let rows = match library.bookmarks(document_id) {
            Ok(rows) => rows,
            Err(error) => {
                self.error = Some(format!("Cannot read bookmarks: {error}"));
                return;
            }
        };

        self.bookmarks = rows;
        self.bookmarks_resolved_all = false;
        self.bookmark_resolutions = self.resolve_bookmarks();
    }

    fn resolve_bookmarks(&self) -> Vec<ResolvedBookmark> {
        let Some(open) = self.current.as_ref() else {
            return Vec::new();
        };
        let Some(document) = open.content.as_ref() else {
            return self
                .bookmarks
                .iter()
                .map(|_| ResolvedBookmark {
                    state: BookmarkState::Unavailable,
                    paragraph: None,
                    word: None,
                    char_offset: 0,
                })
                .collect();
        };

        self.bookmarks
            .iter()
            .map(|row| {
                bookmark::resolve(
                    &open.record.content_hash,
                    document.paragraphs(),
                    &BookmarkAnchor {
                        document_hash: row.document_hash.clone(),
                        paragraph_key: row.paragraph_key.clone(),
                        paragraph: row.paragraph,
                        word: row.word,
                        char_offset: row.char_offset,
                    },
                )
            })
            .collect()
    }

    fn toggle_bookmark(&mut self) {
        if self.loading_document.is_active() {
            return;
        }
        let Some(open) = self.current.as_ref() else {
            self.error = Some("Open a document before adding a bookmark.".to_owned());
            return;
        };
        let Some(paragraph) = self.reading.browse_cursor() else {
            return;
        };
        let Some(text) = open
            .content
            .as_ref()
            .and_then(|document| document.paragraphs().get(paragraph))
            .cloned()
        else {
            return;
        };
        let document_id = open.record.id;
        let hash = open.record.content_hash.clone();
        let word = self.reading.word_cursor();
        let char_offset = word
            .and_then(|word| word_ranges(&text).get(word).map(|range| range.start))
            .unwrap_or(0);
        let anchor = BookmarkAnchor {
            document_hash: hash,
            paragraph_key: bookmark::paragraph_key(&text),
            paragraph,
            word,
            char_offset,
        };
        let snippet = snippet(&text);
        let existing = self
            .bookmarks
            .iter()
            .find(|row| row.paragraph == paragraph && row.word == word)
            .map(|row| row.id);

        let Some(library) = self.library.as_ref() else {
            return;
        };
        let result = if let Some(id) = existing {
            library.delete_bookmark(id)
        } else {
            library
                .add_bookmark(document_id, None, unix_now(), &anchor, &snippet)
                .map(|_| ())
        };
        match result {
            Ok(()) => {
                self.notice = Some(if existing.is_some() {
                    "Bookmark removed.".to_owned()
                } else {
                    "Bookmark added.".to_owned()
                });
                self.reload_bookmarks();
            }
            Err(error) => self.error = Some(format!("Cannot save bookmark: {error}")),
        }
    }

    fn bookmark_overlay(&mut self, ctx: &egui::Context) {
        if !self.bookmarks_resolved_all && !self.bookmarks.is_empty() {
            if self.loading_document.is_active() {
                // The incoming document owns the frame budget. Resolution
                // resumes when the panel is next shown.
            } else if self.pdf_needs_full_extraction() {
                // Bookmark housekeeping never preempts an explicit Play or
                // Search extraction.
                if self.pending_pdf.is_none() {
                    self.pending_pdf = Some(PendingPdfAction::Bookmarks);
                }
            } else {
                let result = self
                    .current
                    .as_mut()
                    .and_then(|open| open.content.as_mut())
                    .and_then(|document| document.pdf_view_mut())
                    .map_or(Ok(()), |pdf| pdf.ensure_all());
                match result {
                    Ok(()) => {
                        self.bookmark_resolutions = self.resolve_bookmarks();
                        self.bookmarks_resolved_all = true;
                    }
                    Err(error) => self.error = Some(error.to_string()),
                }
            }
        }
        let mut open = self.show_bookmarks;
        let mut jump = None;
        let mut delete = None;
        let rows = self.bookmarks.clone();
        let resolutions = self.bookmark_resolutions.clone();
        let jumps_ready = !self.pdf_needs_full_extraction();
        let slot = self.popups.slot(Popup::Bookmarks);
        let (centre, placement) =
            popup_centre(*slot, self.show_bookmarks, ctx.current_pass_index() > 0);
        *slot = placement;
        if centre {
            ctx.request_discard("centre the bookmarks window");
        }

        centred_window(egui::Window::new("Bookmarks"), centre, ctx)
            .open(&mut open)
            .show(ctx, |ui| {
                popup_body(ui);
                if rows.is_empty() {
                    ui.label("No bookmarks in this document.");
                    ui.label("Move the cursor and press m to add one.");
                    return;
                }
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for (index, row) in rows.iter().enumerate() {
                            let resolution = &resolutions[index];
                            ui.horizontal(|ui| {
                                let text = if row.snippet.is_empty() {
                                    format!("Paragraph {}", row.paragraph + 1)
                                } else {
                                    row.snippet.clone()
                                };
                                if ui
                                    .add_enabled(
                                        jumps_ready && resolution.state.is_jumpable(),
                                        egui::Button::new(text).min_size(egui::vec2(400.0, 22.0)),
                                    )
                                    .clicked()
                                {
                                    jump = Some(index);
                                }
                                ui.label(resolution.state.label());
                                if ui.small_button("Delete").clicked() {
                                    delete = Some(index);
                                }
                            });
                        }
                    });
            });

        self.show_bookmarks = open;
        if let Some(index) = delete
            && let Some(row) = rows.get(index)
            && let Some(library) = self.library.as_ref()
        {
            match library.delete_bookmark(row.id) {
                Ok(()) => {
                    self.notice = Some("Bookmark removed.".to_owned());
                    self.reload_bookmarks();
                }
                Err(error) => self.error = Some(format!("Cannot delete bookmark: {error}")),
            }
        }
        if let Some(index) = jump
            && let (Some(row), Some(resolution)) = (rows.get(index), resolutions.get(index))
        {
            self.jump_to_bookmark(row.clone(), resolution.clone());
        }
    }

    fn jump_to_bookmark(&mut self, row: BookmarkRow, resolution: ResolvedBookmark) {
        if self.pdf_needs_full_extraction() {
            return;
        }
        let Some(paragraph) = resolution.paragraph else {
            return;
        };
        let current = self.reading.browse_cursor().unwrap_or(paragraph);
        self.follow_direction = if paragraph < current { -1 } else { 1 };
        self.follow_suspended = false;
        self.audio_follow = false;
        self.reveal = None;
        self.pdf_reveal_page = None;
        self.pdf_page_override = None;
        self.reading.set_cursor(paragraph, resolution.word);
        self.show_bookmarks = false;

        if resolution.state.needs_rewrite()
            && let Some(open) = self.current.as_ref()
            && let Some(text) = open
                .content
                .as_ref()
                .and_then(|document| document.paragraphs().get(paragraph))
                .cloned()
        {
            let anchor = BookmarkAnchor {
                document_hash: open.record.content_hash.clone(),
                paragraph_key: bookmark::paragraph_key(&text),
                paragraph,
                word: resolution.word,
                char_offset: resolution.char_offset,
            };
            if let Some(library) = self.library.as_ref() {
                let snippet = snippet(&text);
                match library.rewrite_bookmark(
                    row.id,
                    paragraph,
                    resolution.word,
                    &anchor,
                    &snippet,
                ) {
                    Ok(()) => self.reload_bookmarks(),
                    Err(error) => {
                        self.error = Some(format!("Cannot update bookmark: {error}"));
                    }
                }
            }
        }
    }

    fn open_search(&mut self) {
        if self.loading_document.is_active() {
            return;
        }
        self.error = None;
        if self.pdf_needs_full_extraction() {
            self.pending_pdf = Some(PendingPdfAction::Search);
            return;
        }
        self.open_search_ready();
    }

    fn open_search_ready(&mut self) {
        let paragraphs = self
            .current
            .as_ref()
            .and_then(|open| open.content.as_ref())
            .map(|document| document.paragraphs().to_vec())
            .unwrap_or_default();
        self.search.open();
        self.search.refresh(&paragraphs);
        self.search_focus = true;
        self.show_chapters = false;
        self.selection = None;
    }

    fn search_strip(&mut self, ctx: &egui::Context) {
        let paragraphs = self
            .current
            .as_ref()
            .and_then(|open| open.content.as_ref())
            .map(|document| document.paragraphs().to_vec())
            .unwrap_or_default();
        let mut close_requested = false;
        let mut jump = None;
        let mut query = self.search.query().to_owned();
        let rect = search_strip_rect(ctx.content_rect());

        egui::Area::new(egui::Id::unique("search_strip"))
            .fixed_pos(rect.min)
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                let inner_width = rect.width() - 20.0;
                egui::Frame::new()
                    .fill(CHROME)
                    .stroke(egui::Stroke::new(
                        1.0,
                        egui::Color32::from_rgb(0x3a, 0x3a, 0x3a),
                    ))
                    .corner_radius(6.0)
                    .inner_margin(egui::Margin::same(10))
                    .show(ui, |ui| {
                        ui.set_width(inner_width);
                        ui.set_min_height(SEARCH_STRIP_HEIGHT - 20.0);
                        ui.horizontal(|ui| {
                            let field_width =
                                (inner_width - 34.0 - ui.spacing().item_spacing.x).max(140.0);
                            let response = ui.add_sized(
                                [field_width, 24.0],
                                egui::TextEdit::singleline(&mut query)
                                    .hint_text("Search this document"),
                            );
                            if self.search_focus {
                                response.request_focus();
                                self.search_focus = false;
                            }
                            if ui.button("×").on_hover_text("Close search").clicked() {
                                close_requested = true;
                            }
                        });
                        if query != self.search.query() {
                            self.search.set_query(query, &paragraphs);
                            jump = self.search.active_index();
                        }
                        if ui.input(|input| input.key_pressed(egui::Key::Enter)) {
                            if ui.input(|input| input.modifiers.shift) {
                                self.search.previous();
                            } else {
                                self.search.next();
                            }
                            jump = self.search.active_index();
                        }
                        if ui.input(|input| input.key_pressed(egui::Key::Escape)) {
                            close_requested = true;
                        }
                        ui.horizontal(|ui| {
                            let matches = self.search.matches().len();
                            ui.label(format!(
                                "{} match{}",
                                matches,
                                if matches == 1 { "" } else { "es" }
                            ));
                            if let Some(index) = self.search.active_index() {
                                ui.label(format!("{} of {matches}", index + 1));
                            }
                            if ui.button("Previous").clicked() {
                                self.search.previous();
                                jump = self.search.active_index();
                            }
                            if ui.button("Next").clicked() {
                                self.search.next();
                                jump = self.search.active_index();
                            }
                        });
                        if close_requested {
                            surrender_text_focus(ui);
                        }
                    });
            });

        self.search_focus = false;
        if close_requested {
            self.search.close();
        }
        if let Some(index) = jump {
            self.jump_to_search_match(index);
        }
    }

    fn jump_to_search_match(&mut self, index: usize) {
        let Some(search_match) = self.search.matches().get(index).cloned() else {
            return;
        };
        self.pdf_reveal_page = None;
        self.pdf_page_override = None;
        let word = self
            .current
            .as_ref()
            .and_then(|open| open.content.as_ref())
            .and_then(|document| document.paragraphs().get(search_match.paragraph))
            .and_then(|text| {
                word_ranges(text)
                    .iter()
                    .position(|range| range.contains(&search_match.range.start))
            });
        self.selection = None;
        self.reading.set_cursor(search_match.paragraph, word);
        // Search navigation reveals the match itself and leaves auto-follow
        // suspended so playback cannot pull the view away from it.
        self.audio_follow = false;
        self.follow_suspended = true;
        self.follow_direction = 0;
        self.reveal = Some(Reveal {
            paragraph: search_match.paragraph,
            range: Some(search_match.range),
        });
    }

    fn relink_window(&mut self, ctx: &egui::Context) {
        let Some(record) = self.relink.clone() else {
            return;
        };
        let mut open = true;
        let mut choose = false;
        let slot = self.popups.slot(Popup::Relink);
        let (centre, placement) = popup_centre(*slot, true, ctx.current_pass_index() > 0);
        *slot = placement;
        if centre {
            ctx.request_discard("centre the re-link window");
        }

        centred_window(egui::Window::new("Re-link document"), centre, ctx)
            .open(&mut open)
            .show(ctx, |ui| {
                popup_body(ui);
                ui.label(format!("The file for \"{}\" is missing.", record.title));
                ui.monospace(&record.path);
                ui.label("Choose the same file at its new location. The content hash must match.");
                if let Some(error) = &self.relink_error {
                    ui.colored_label(egui::Color32::RED, error);
                }
                if ui.button("Choose replacement…").clicked() {
                    choose = true;
                }
            });

        if !open {
            self.relink = None;
            self.relink_error = None;
        }
        if choose {
            let picked = rfd::FileDialog::new()
                .add_filter("Documents", &["epub", "pdf", "md", "markdown", "txt"])
                .pick_file();
            if let Some(path) = picked {
                self.try_relink(record, path);
            }
        }
    }

    fn try_relink(&mut self, record: DocumentRecord, path: PathBuf) {
        let path = match std::fs::canonicalize(&path) {
            Ok(path) => path,
            Err(error) => {
                self.relink_error = Some(format!("Cannot open {}: {error}", path.display()));
                return;
            }
        };
        let bytes = match std::fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) => {
                self.relink_error = Some(format!("Cannot read {}: {error}", path.display()));
                return;
            }
        };
        if content_hash(&bytes) != record.content_hash {
            self.relink_error =
                Some("That file's content hash does not match the bookmarked document.".to_owned());
            return;
        }
        let Some(format) = Format::from_path(&path) else {
            self.relink_error = Some("Unsupported document format.".to_owned());
            return;
        };
        let title = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or(&record.title)
            .to_owned();
        let Some(library) = self.library.as_ref() else {
            return;
        };
        match library.relink_document(record.id, &path, &record.content_hash, format, &title) {
            Ok(_) => {
                self.relink = None;
                self.relink_error = None;
                self.notice = Some("Document re-linked.".to_owned());
                self.open_path(path);
            }
            Err(error) => self.relink_error = Some(format!("Cannot re-link document: {error}")),
        }
    }

    fn prompt_relink(&mut self, record: DocumentRecord) {
        self.error = Some(format!(
            "File not found: {}. Choose Re-link to point at the moved file.",
            record.path
        ));
        self.relink = Some(record);
        self.relink_error = None;
    }

    fn open_recent(&mut self, record: DocumentRecord) {
        if Path::new(&record.path).exists() {
            self.open_path(PathBuf::from(record.path));
        } else {
            self.prompt_relink(record);
        }
    }

    fn apply_captured_binding(&mut self, action: Action, binding: Binding) {
        match self.keymap.bind(action, binding) {
            Ok(()) => {
                self.keybind_error = None;
                self.capturing = None;
                self.save_keymap();
            }
            Err(conflict) => {
                self.keybind_error = Some(format!(
                    "{} is already bound to {}.",
                    binding.label(),
                    conflict.label()
                ));
            }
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

    /// True when a text edit owns the keyboard. Escape clears egui's focus in
    /// `begin_pass`, before this frame runs, so the previous frame's focus is
    /// kept too: the Escape press must cancel the field without also firing
    /// `ClearCursor`.
    fn text_input_focused(&self, ctx: &egui::Context) -> bool {
        self.text_focus_last_frame || ctx.text_edit_focused()
    }

    /// True when reader shortcuts may act. A focused text edit owns the
    /// keyboard, so bare keys must insert text instead of firing bindings.
    fn reader_keys_active(&self, ctx: &egui::Context) -> bool {
        self.capturing.is_none() && !self.keys_blocked && !self.text_input_focused(ctx)
    }

    /// True when document reading and transport may act. A file load makes
    /// the reading area and transport modal until it finishes.
    fn document_input_active(&self, ctx: &egui::Context) -> bool {
        self.reader_keys_active(ctx) && !self.file_load_active()
    }

    /// True while an EPUB parse or a full PDF extraction owns the overlay.
    fn file_load_active(&self) -> bool {
        self.loading_document.is_active() || self.pending_pdf.is_some()
    }

    fn has_readable_document(&self) -> bool {
        self.current
            .as_ref()
            .is_some_and(|open| open.content.is_some())
    }

    /// Captures Vim-style count digits before normal shortcut dispatch. Returns
    /// true when the frame's keys were consumed by count input or its cancel.
    fn handle_count_keys(&mut self, ctx: &egui::Context) -> bool {
        let events = ctx.input(|input| input.events.clone());
        if self.count_notice.is_some()
            && events.iter().any(|event| {
                matches!(
                    event,
                    egui::Event::Key { pressed: true, .. }
                        | egui::Event::PointerButton { pressed: true, .. }
                        | egui::Event::MouseWheel { .. }
                )
            })
        {
            self.count_notice = None;
        }
        if !self.reader_keys_active(ctx) || self.file_load_active() || !self.has_readable_document()
        {
            return false;
        }
        let go_pressed = self.keymap.action_pressed(ctx, Action::FirstParagraph)
            || self.keymap.action_pressed(ctx, Action::LastParagraph);
        self.apply_count_events(&events, go_pressed)
    }

    fn apply_count_events(&mut self, events: &[egui::Event], go_pressed: bool) -> bool {
        let mut consumed = false;
        for event in events {
            let egui::Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } = event
            else {
                continue;
            };
            let plain = !modifiers.ctrl && !modifiers.command && !modifiers.alt && !modifiers.shift;
            if plain && let Some(digit) = digit_from_key(*key) {
                if !self.pending_count.is_empty() || digit != '0' {
                    self.pending_count.push(digit);
                    self.count_notice = None;
                    consumed = true;
                }
            } else if *key == egui::Key::Escape && !self.pending_count.is_empty() {
                self.pending_count.clear();
                consumed = true;
            } else if !self.pending_count.is_empty() && !go_pressed {
                self.pending_count.clear();
            }
        }
        consumed
    }

    fn count_strip(&self, ctx: &egui::Context) {
        let text = if !self.pending_count.is_empty() {
            self.pending_count.clone()
        } else if let Some(notice) = &self.count_notice {
            notice.clone()
        } else {
            return;
        };
        let screen = ctx.content_rect();
        let bottom = screen.bottom() - TRANSPORT_HEIGHT - SEARCH_STRIP_GAP;
        let pos = egui::pos2(screen.left() + SEARCH_STRIP_MARGIN, bottom - 32.0);
        egui::Area::new(egui::Id::unique("count_strip"))
            .fixed_pos(pos)
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(CHROME)
                    .stroke(egui::Stroke::new(
                        1.0,
                        egui::Color32::from_rgb(0x3a, 0x3a, 0x3a),
                    ))
                    .corner_radius(6.0)
                    .inner_margin(egui::Margin::symmetric(10, 5))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(text).monospace().color(CHROME_TEXT),
                                )
                                .wrap_mode(egui::TextWrapMode::Extend),
                            );
                        });
                    });
            });
    }

    /// True when the copy action fired this frame.
    ///
    /// egui-winit turns the default `Ctrl+C` into `Event::Copy` instead of a
    /// `Key::C` press, so the keymap alone never sees it. Keep a remapped copy
    /// action working through the keymap, and only claim the clipboard event
    /// when no text widget owns focus.
    fn copy_shortcut_pressed(&self, ctx: &egui::Context) -> bool {
        if self.keymap.action_pressed(ctx, Action::Copy) {
            return true;
        }
        self.keymap.binding(Action::Copy) == Binding::ctrl(egui::Key::C)
            && ctx.memory(|memory| memory.focused().is_none())
            && ctx.input(|input| {
                input
                    .events
                    .iter()
                    .any(|event| matches!(event, egui::Event::Copy))
            })
    }

    fn selection_text(&self) -> Option<String> {
        let selection = self.selection.as_ref()?;
        let open = self.current.as_ref()?;
        let document = open.content.as_ref()?;
        let Some(epub) = document.epub_view() else {
            return Some(selection.text(document.paragraphs()));
        };

        let (start, end) = selection.normalized();
        let mut parts = Vec::new();
        for block in epub.blocks() {
            let Some(paragraph) = block.paragraph else {
                continue;
            };
            if paragraph < start.paragraph || paragraph > end.paragraph {
                continue;
            }
            let Some(text) = block.kind.display_text() else {
                continue;
            };
            let chars = text.chars().count();
            let from = if paragraph == start.paragraph {
                start.character.min(chars)
            } else {
                0
            };
            let to = if paragraph == end.paragraph {
                end.character.min(chars)
            } else {
                chars
            };
            if from < to {
                parts.push(crate::selection::slice_chars(&text, from..to));
            }
        }
        Some(parts.join("\n\n"))
    }

    fn open_path(&mut self, path: PathBuf) {
        let Some(library) = self.library.as_ref() else {
            self.error = Some("The library is unavailable.".to_owned());
            return;
        };

        if !path.exists() {
            let recent = self
                .recents
                .iter()
                .find(|record| Path::new(&record.path) == path)
                .cloned();
            if let Some(record) = recent {
                self.prompt_relink(record);
            } else {
                self.error = Some(format!("File not found: {}", path.display()));
            }
            return;
        }

        let format = match Format::from_path(&path) {
            Some(format) => format,
            None => {
                self.error = Some(format!("Unsupported format: {}", path.display()));
                return;
            }
        };
        if format == Format::Epub {
            self.start_epub_load(path);
        } else {
            match load_document(library, &path, unix_now()) {
                Ok(record) => self.start_document_load(record),
                Err(error) => self.error = Some(error),
            }
        }

        self.refresh_recents();
    }

    /// Accepts a library record and parses its content. TXT, Markdown, and PDF
    /// load on the UI thread; EPUB goes to a background thread.
    fn start_document_load(&mut self, record: DocumentRecord) {
        self.prepare_document_load();

        if record.format == Format::Epub {
            self.begin_epub_load(PathBuf::from(&record.path), unix_now());
            return;
        }

        let content = self.load_reading_document(&record);
        self.install_document(record, content);
    }

    fn start_epub_load(&mut self, path: PathBuf) {
        self.prepare_document_load();
        self.begin_epub_load(path, unix_now());
    }

    fn prepare_document_load(&mut self) {
        self.cancel_open_work();
        self.error = None;
        self.notice = None;
        self.pending_count.clear();
        self.count_notice = None;
        self.pdf_reveal_page = None;
        self.pdf_page_override = None;
        self.relink = None;
        self.relink_error = None;
    }

    /// Starts the EPUB read, hash, and parse before any of them touch the UI
    /// thread. The library write waits for the hash on the main thread.
    fn begin_epub_load(&mut self, path: PathBuf, now: i64) {
        let generation = self.loading_document.begin(move || {
            let path = std::fs::canonicalize(&path)
                .map_err(|error| format!("Cannot open {}: {error}", path.display()))?;
            let bytes = std::fs::read(&path)
                .map_err(|error| format!("Cannot read {}: {error}", path.display()))?;
            let content_hash = content_hash(&bytes);
            let document = EpubReaderDocument::open(&path).map_err(|error| error.to_string())?;
            Ok(LoadedEpub {
                path,
                content_hash,
                document,
            })
        });
        self.pending_document = Some(PendingDocument { generation, now });
    }

    /// Drops every load tied to the outgoing document and pauses audible
    /// playback. A successful swap then drops the paused player.
    fn cancel_open_work(&mut self) {
        self.loading_document.cancel();
        self.pending_document = None;
        self.loading_player.cancel();
        self.pending_playback = None;
        self.playback_spin = None;
        self.pending_pdf = None;
        if let Some(player) = self.player.as_mut() {
            player.stop();
        }
    }

    fn install_document(&mut self, record: DocumentRecord, content: Option<Box<dyn Document>>) {
        self.selection = None;
        self.search.clear();
        self.show_bookmarks = false;
        self.pending_count.clear();
        self.count_notice = None;
        self.pdf_reveal_page = None;
        self.pdf_page_override = None;
        let count = content
            .as_ref()
            .map_or(0, |document| document.paragraphs().len());
        self.reading.open(count);
        self.scroll_offset = 0.0;
        self.follow_direction = 0;
        self.follow_suspended = false;
        self.audio_follow = true;
        self.reveal = None;
        self.contents_active = None;
        self.show_chapters = false;
        self.paragraph_heights.clear();
        self.layout_font_size = 0.0;
        self.layout_width = 0.0;
        self.epub_block_heights.clear();
        self.epub_layout_font_size = 0.0;
        self.epub_layout_width = 0.0;
        self.pdf_textures.clear();
        self.pdf_texture_width = 0.0;
        if let Some(player) = self.player.take() {
            discard_player(player);
        }
        self.playback_spin = None;
        self.current = Some(OpenDocument { record, content });
        self.reload_bookmarks();
    }

    fn load_reading_document(&mut self, record: &DocumentRecord) -> Option<Box<dyn Document>> {
        if !matches!(
            record.format,
            Format::Txt | Format::Markdown | Format::Pdf | Format::Epub
        ) {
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

    fn chapters(&self) -> &[Chapter] {
        self.current
            .as_ref()
            .and_then(|open| open.content.as_deref())
            .map_or(&[], Document::chapters)
    }

    fn current_chapter_position(&self, document: &dyn Document) -> Option<ChapterPosition> {
        let paragraph = self
            .player
            .as_ref()
            .and_then(PlaybackPlayer::highlight)
            .map(|position| position.paragraph)
            .or_else(|| self.reading.browse_cursor())?;

        document
            .pdf_view()
            .map_or(Some(ChapterPosition::Paragraph(paragraph)), |pdf| {
                pdf.page_of_paragraph(paragraph)
                    .map(ChapterPosition::PdfPage)
            })
    }

    fn move_to_adjacent_chapter(&mut self, delta: isize) {
        if self.file_load_active() {
            return;
        }
        let Some(document) = self
            .current
            .as_ref()
            .and_then(|open| open.content.as_deref())
        else {
            return;
        };
        let targets = chapter_positions(document.chapters());
        let Some(target) =
            adjacent_chapter(&targets, self.current_chapter_position(document), delta)
        else {
            return;
        };
        self.jump_to_chapter(target);
    }

    fn jump_to_chapter(&mut self, target: ChapterPosition) {
        let paragraph = match target {
            ChapterPosition::Paragraph(paragraph) => Some(paragraph),
            ChapterPosition::PdfPage(page) => {
                let result = self
                    .current
                    .as_mut()
                    .and_then(|open| open.content.as_mut())
                    .and_then(|document| document.pdf_view_mut())
                    .map_or(Ok(None), |pdf| pdf.first_paragraph_on_or_after_page(page));
                match result {
                    Ok(paragraph) => paragraph,
                    Err(error) => {
                        self.error = Some(error.to_string());
                        return;
                    }
                }
            }
        };
        let Some(paragraph) = paragraph else {
            return;
        };

        self.reading.set_cursor(paragraph, None);
        self.follow_direction = 0;
        self.follow_suspended = false;
        self.audio_follow = false;
        self.reveal = None;
        self.pdf_reveal_page = None;
        self.pdf_page_override = None;
        self.show_chapters = false;
    }

    fn jump_to_pdf_page(&mut self, requested: usize) {
        enum PageJump {
            NotPdf,
            OutOfRange { total: usize },
            Failed(String),
            Jumped(Option<usize>),
        }

        let outcome = match self
            .current
            .as_mut()
            .and_then(|open| open.content.as_mut())
            .and_then(|document| document.pdf_view_mut())
        {
            None => PageJump::NotPdf,
            Some(pdf) => {
                let total = pdf.page_count();
                if requested == 0 || requested > total {
                    PageJump::OutOfRange { total }
                } else {
                    let index = requested - 1;
                    match pdf.ensure_through(index) {
                        Err(error) => PageJump::Failed(error.to_string()),
                        Ok(()) => {
                            let paragraph = pdf
                                .pages()
                                .get(index)
                                .and_then(|page| {
                                    page.paragraphs.first().map(|paragraph| paragraph.paragraph)
                                })
                                .or_else(|| {
                                    pdf.pages().iter().skip(index + 1).find_map(|page| {
                                        page.paragraphs.first().map(|paragraph| paragraph.paragraph)
                                    })
                                });
                            PageJump::Jumped(paragraph)
                        }
                    }
                }
            }
        };

        match outcome {
            PageJump::NotPdf => {
                self.count_notice = Some("Page numbers are PDF-only.".to_owned());
            }
            PageJump::OutOfRange { total } => {
                self.count_notice = Some(format!("Page {requested} is out of range (1-{total})."));
            }
            PageJump::Failed(error) => self.error = Some(error),
            PageJump::Jumped(paragraph) => {
                if let Some(paragraph) = paragraph {
                    self.reading.set_cursor(paragraph, None);
                }
                self.pdf_reveal_page = Some(requested - 1);
                self.pdf_page_override = Some(requested - 1);
                self.follow_direction = 0;
                self.follow_suspended = true;
                self.audio_follow = false;
                self.reveal = None;
                self.selection = None;
                self.count_notice = None;
            }
        }
    }

    fn player_load_pending(&self) -> bool {
        self.pending_playback.is_some() || self.loading_player.is_active()
    }

    /// Starts playback at the browse word, or the paragraph start when no word
    /// cursor is set. Playback continues into the following paragraphs.
    fn start_playback(&mut self) {
        if self.player_load_pending() {
            return;
        }
        if matches!(self.pending_pdf, Some(PendingPdfAction::Play(_))) {
            return;
        }
        self.error = None;
        let Some(target) = self.play_target() else {
            return;
        };
        self.start_playback_at(target);
    }

    fn play_target(&mut self) -> Option<StartTarget> {
        let Some(open) = self.current.as_ref() else {
            self.error = Some("Open a document before playing.".to_owned());
            return None;
        };
        let Some(document) = open.content.as_ref() else {
            self.error = Some("This document has no readable text yet.".to_owned());
            return None;
        };
        let paragraph = self.reading.browse_cursor()?;
        let text = document.paragraphs().get(paragraph)?;
        Some(StartTarget {
            paragraph,
            source: self
                .reading
                .word_cursor()
                .and_then(|word| word_ranges(text).get(word).map(|range| range.start)),
        })
    }

    fn start_playback_at(&mut self, target: StartTarget) {
        self.error = None;
        if self.pdf_needs_full_extraction() {
            self.pending_pdf = Some(PendingPdfAction::Play(target));
            return;
        }
        let Some((schedule, content_hash)) = self.playback_plan(target) else {
            return;
        };
        if self.player.is_some() {
            self.start_session(target, schedule, content_hash);
        } else {
            self.spawn_player(target, schedule, content_hash);
        }
    }

    fn pdf_needs_full_extraction(&self) -> bool {
        self.current
            .as_ref()
            .and_then(|open| open.content.as_ref())
            .and_then(|document| document.pdf_view())
            .is_some_and(|pdf| !pdf.is_fully_extracted())
    }

    fn playback_plan(&mut self, target: StartTarget) -> Option<(Vec<PlaybackBlock>, String)> {
        let Some(open) = self.current.as_ref() else {
            self.error = Some("Open a document before playing.".to_owned());
            return None;
        };
        let Some(document) = open.content.as_ref() else {
            self.error = Some("This document has no readable text yet.".to_owned());
            return None;
        };
        let schedule = playback_schedule(document.as_ref());
        if !schedule
            .iter()
            .any(|block| block.paragraph == target.paragraph)
        {
            self.error = Some("This paragraph has no spoken text.".to_owned());
            return None;
        }
        Some((schedule, open.record.content_hash.clone()))
    }

    fn start_session(
        &mut self,
        target: StartTarget,
        schedule: Vec<PlaybackBlock>,
        content_hash: String,
    ) {
        if self.player.is_none() {
            return;
        }
        self.begin_playback_spin();
        let player = self.player.as_mut().expect("player checked above");
        let pronunciations = self.pronunciations.digest();
        player.start(
            &content_hash,
            schedule,
            target,
            &self.voice,
            self.speed_percent,
            &pronunciations,
        );
        self.audio_follow = true;
        self.follow_suspended = false;
        self.reveal = None;
    }

    fn begin_playback_spin(&mut self) {
        let shown = self.start_spinner_visible();
        let now = Instant::now();
        self.playback_spin = Some(PlaybackSpin {
            since: now,
            shown_since: shown.then_some(now),
        });
    }

    /// True while the playbar glyph should be a spinner. A cold player load
    /// shows immediately; an ordinary start waits out the delay.
    fn start_spinner_visible(&self) -> bool {
        if self.player_load_pending() {
            return true;
        }
        self.playback_spin
            .as_ref()
            .is_some_and(|spin| spin.shown_since.is_some())
    }

    fn update_playback_spin(&mut self) {
        if self.player_load_pending() {
            if let Some(spin) = self.playback_spin.as_mut() {
                spin.shown_since.get_or_insert_with(Instant::now);
            }
            return;
        }
        let Some(spin) = self.playback_spin.as_mut() else {
            return;
        };
        let generating = self
            .player
            .as_ref()
            .is_some_and(PlaybackPlayer::is_generating);
        let requested = spin.since.elapsed();
        let visible = spin
            .shown_since
            .map_or(Duration::ZERO, |since| since.elapsed());
        match spin_should_show(spin.shown_since.is_some(), generating, requested, visible) {
            Some(true) => {
                spin.shown_since.get_or_insert_with(Instant::now);
            }
            Some(false) => spin.shown_since = None,
            None => self.playback_spin = None,
        }
    }

    /// Builds the player off the UI thread. The thread opens audio, verifies
    /// the model, creates the ONNX session, and spawns the TTS worker.
    fn spawn_player(
        &mut self,
        target: StartTarget,
        schedule: Vec<PlaybackBlock>,
        content_hash: String,
    ) {
        let Some(data) = self.data.clone() else {
            self.error = Some("The app data directory is unavailable.".to_owned());
            return;
        };
        let Some(model) = self.model.clone() else {
            self.error = Some("The Kokoro model store is unavailable.".to_owned());
            return;
        };
        if !model.present() {
            self.show_settings = true;
            self.settings_tab = SettingsTab::Model;
            self.error = Some("Download the Kokoro model and voices before playing.".to_owned());
            return;
        }

        let threads = crate::kokoro::resolve_intra_threads(self.inference_threads);
        let pronunciations = self.pronunciations.clone();
        let volume = self.volume;
        self.begin_playback_spin();
        let generation = self.loading_player.begin(move || {
            let output = AudioOutput::open().map_err(|error| error.to_string())?;
            output.set_volume(volume);
            let synthesizer =
                KokoroSynthesizer::from_data_with_threads(&data, threads, &pronunciations)
                    .map_err(|error| error.to_string())?;
            let worker = TtsWorker::spawn(synthesizer, AudioCache::from_app_data(&data));
            Ok(PlaybackPlayer::new(worker, output))
        });
        self.pending_playback = Some(PendingPlayback {
            generation,
            target,
            schedule,
            content_hash,
            threads,
        });
    }

    fn finish_player_load(&mut self) {
        let Some(completed) = self.loading_player.poll() else {
            return;
        };
        let Some(pending) = self.pending_playback.take() else {
            return;
        };
        if pending.generation != completed.generation {
            return;
        }
        match completed.result {
            Ok(mut player) => {
                player.set_volume(self.volume);
                let pronunciations = self.pronunciations.digest();
                player.start(
                    &pending.content_hash,
                    pending.schedule,
                    pending.target,
                    &self.voice,
                    self.speed_percent,
                    &pronunciations,
                );
                self.active_threads = Some(pending.threads);
                self.player = Some(player);
                self.audio_follow = true;
                self.follow_suspended = false;
                self.reveal = None;
                if let Some(perf) = self.perf.as_mut() {
                    perf.model_ready(true);
                }
            }
            Err(error) => {
                self.error = Some(error);
                self.playback_spin = None;
                if let Some(perf) = self.perf.as_mut() {
                    perf.model_ready(false);
                }
            }
        }
    }

    fn cancel_player_load(&mut self) {
        self.loading_player.cancel();
        self.pending_playback = None;
        self.playback_spin = None;
    }

    fn poll_background_loads(&mut self, ctx: &egui::Context) {
        self.finish_document_load();
        self.finish_player_load();
        self.advance_pdf_action();
        self.update_playback_spin();
        if self.loading_document.is_active()
            || self.player_load_pending()
            || self.playback_spin.is_some()
            || self.pending_pdf.is_some()
        {
            ctx.request_repaint();
        }
    }

    fn finish_document_load(&mut self) {
        let Some(completed) = self.loading_document.poll() else {
            return;
        };
        let Some(pending) = self.pending_document.take() else {
            return;
        };
        if pending.generation != completed.generation {
            return;
        }
        match completed.result {
            Ok(loaded) => {
                let Some(library) = self.library.as_ref() else {
                    self.error = Some("The library is unavailable.".to_owned());
                    return;
                };
                let title = loaded
                    .path
                    .file_stem()
                    .and_then(|stem| stem.to_str())
                    .unwrap_or("Untitled")
                    .to_owned();
                let record = library.open_document(
                    &loaded.path,
                    &loaded.content_hash,
                    Format::Epub,
                    &title,
                    pending.now,
                );
                match record {
                    Ok(record) => {
                        self.install_document(record, Some(Box::new(loaded.document)));
                        self.refresh_recents();
                    }
                    Err(error) => self.error = Some(error.to_string()),
                }
            }
            Err(error) => self.error = Some(error),
        }
    }

    /// Extracts at most one slice of a full PDF. When the document is
    /// complete, resumes the one pending Play, Search, or bookmark action.
    fn advance_pdf_action(&mut self) {
        let Some(action) = self.pending_pdf.take() else {
            return;
        };
        if self.loading_document.is_active() {
            self.pending_pdf = Some(action);
            return;
        }

        let started = Instant::now();
        let mut complete = false;
        let mut failure = None;
        {
            let Some(open) = self.current.as_mut() else {
                return;
            };
            match open
                .content
                .as_mut()
                .and_then(|document| document.pdf_view_mut())
            {
                Some(pdf) => {
                    if pdf.is_fully_extracted() {
                        complete = true;
                    } else {
                        loop {
                            if let Err(error) = pdf.ensure_next_page() {
                                failure = Some(error.to_string());
                                break;
                            }
                            if pdf.is_fully_extracted() {
                                complete = true;
                                break;
                            }
                            if started.elapsed() >= PDF_EXTRACT_BUDGET {
                                break;
                            }
                        }
                    }
                }
                None => complete = true,
            }
        }

        if let Some(error) = failure {
            self.error = Some(error);
            return;
        }
        if !complete {
            self.pending_pdf = Some(action);
            return;
        }
        self.resume_pdf_action(action);
    }

    fn resume_pdf_action(&mut self, action: PendingPdfAction) {
        match action {
            PendingPdfAction::Play(target) => self.start_playback_at(target),
            PendingPdfAction::Search => self.open_search_ready(),
            PendingPdfAction::Bookmarks => {}
        }
    }

    fn loading_overlay_label(&self) -> Option<&'static str> {
        if self.loading_document.is_active() {
            Some("Loading document…")
        } else if self.pending_pdf.is_some() {
            Some("Loading pages…")
        } else {
            None
        }
    }

    fn change_speed(&mut self, delta: i16) {
        let next = stepped_speed(self.speed_percent, delta);
        self.speed_percent = next;
        if let Some(player) = self.player.as_mut() {
            player.change_speed(next);
        }
        self.save_preferences();
    }

    fn set_voice(&mut self, voice: impl Into<String>) {
        let voice = voice.into();
        if self.voice == voice {
            return;
        }
        self.voice = voice.clone();
        if let Some(player) = self.player.as_mut() {
            player.change_voice(&voice);
        }
        self.save_preferences();
    }

    fn pronunciation_reload_enabled(&self, draft: &str) -> bool {
        pronunciation_reload_ready(
            draft,
            self.player
                .as_ref()
                .map(PlaybackPlayer::pronunciation_digest),
            &self.pronunciations.digest(),
        )
    }

    /// Parses, saves, and applies the editor text to the live worker.
    fn save_pronunciation_text(&mut self, text: &str) -> Option<String> {
        match PronunciationMap::parse(text) {
            Ok((map, normalized)) => {
                let saved = self
                    .library
                    .as_ref()
                    .map_or(Ok(()), |library| library.set_pronunciations(&normalized));
                match saved {
                    Ok(()) => {
                        self.pronunciations = map;
                        self.pronunciation_text = normalized.clone();
                        self.pronunciation_error = None;
                        if self.player_load_pending() {
                            self.cancel_player_load();
                        } else {
                            let map = self.pronunciations.clone();
                            if let Some(player) = self.player.as_mut() {
                                player.set_pronunciations(&map);
                            }
                        }
                        self.notice = Some("Pronunciation reloaded.".to_owned());
                        Some(normalized)
                    }
                    Err(error) => {
                        self.error = Some(format!("Cannot save pronunciations: {error}"));
                        None
                    }
                }
            }
            Err(errors) => {
                self.pronunciation_error = Some(join_parse_errors(&errors));
                None
            }
        }
    }

    fn open_settings(&mut self, tab: SettingsTab) {
        self.show_settings = true;
        self.settings_tab = tab;
        self.show_chapters = false;
        if tab != SettingsTab::Keybinds {
            self.capturing = None;
            self.keybind_error = None;
        }
    }

    fn open_contents(&mut self) {
        if self.file_load_active() {
            return;
        }
        self.show_chapters = true;
        self.contents_active = None;
        self.show_settings = false;
        self.settings_speed_percent = None;
        self.settings_pronunciation = None;
        self.capturing = None;
        self.keybind_error = None;
        self.search.close();
        self.show_bookmarks = false;
        self.show_about = false;
        self.show_licenses = false;
    }

    fn chapter_sidebar(&mut self, ctx: &egui::Context) {
        let chapters = self.chapters().to_vec();
        let current = self
            .current
            .as_ref()
            .and_then(|open| open.content.as_deref())
            .and_then(|document| self.current_chapter_position(document));
        let mut selected = None;
        let mut close = false;
        let active_index = current_chapter_index(&chapters, current);
        let scroll_active = active_index != self.contents_active;
        self.contents_active = active_index;

        let screen = ctx.content_rect();
        let width = SIDEBAR_WIDTH.min((screen.width() - 24.0).max(160.0));
        let top = screen.top() + TOP_BAR_HEIGHT;
        let bottom = screen.bottom() - TRANSPORT_HEIGHT;
        let height = (bottom - top).max(120.0);

        egui::Area::new(egui::Id::unique("contents_sidebar"))
            .order(egui::Order::Foreground)
            .fixed_pos(egui::pos2(screen.left(), top))
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(CHROME)
                    .inner_margin(10)
                    .show(ui, |ui| {
                        ui.set_width(width - 20.0);
                        ui.set_min_height(height - 20.0);
                        ui.horizontal(|ui| {
                            ui.heading("Contents");
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui.small_button("Close").clicked() {
                                        close = true;
                                    }
                                },
                            );
                        });
                        ui.separator();
                        if chapters.is_empty() {
                            ui.label("No chapters in this document.");
                        } else {
                            egui::ScrollArea::vertical()
                                .max_height(height - 68.0)
                                .show(ui, |ui| {
                                    for (index, chapter) in chapters.iter().enumerate() {
                                        let active = chapter_is_current(&chapters, index, current);
                                        let (row, response) = ui.allocate_exact_size(
                                            egui::vec2(ui.available_width(), SIDEBAR_ROW_HEIGHT),
                                            egui::Sense::click(),
                                        );
                                        let painter = ui.painter().with_clip_rect(row);
                                        if response.hovered() {
                                            painter.rect_filled(
                                                row,
                                                0.0,
                                                egui::Color32::from_rgba_unmultiplied(
                                                    255, 255, 255, 10,
                                                ),
                                            );
                                        }
                                        if active {
                                            painter.rect_filled(
                                                row,
                                                0.0,
                                                egui::Color32::from_rgba_unmultiplied(
                                                    0x2d, 0x73, 0xeb, 60,
                                                ),
                                            );
                                        }
                                        // One fixed-height row: long chapter titles are
                                        // elided at the sidebar edge, never painted over
                                        // the page card.
                                        let text_x =
                                            row.left() + 10.0 + chapter.depth as f32 * 12.0;
                                        let color = if active { CHROME_TEXT } else { CHROME_WEAK };
                                        let mut job = egui::text::LayoutJob::simple_singleline(
                                            chapter.title.clone(),
                                            egui::FontId::proportional(14.0),
                                            color,
                                        );
                                        job.wrap.max_width = (row.right() - text_x - 8.0).max(1.0);
                                        job.wrap.max_rows = 1;
                                        job.wrap.break_anywhere = true;
                                        let galley = painter.layout_job(job);
                                        painter.galley(
                                            egui::pos2(
                                                text_x,
                                                row.center().y - galley.size().y * 0.5,
                                            ),
                                            galley.clone(),
                                            color,
                                        );
                                        if scroll_active && Some(index) == active_index {
                                            response.scroll_to_me(Some(egui::Align::Center));
                                        }
                                        let response = if galley.elided {
                                            response.on_hover_text(&chapter.title)
                                        } else {
                                            response
                                        };
                                        if response.clicked() {
                                            selected = Some(index);
                                        }
                                    }
                                });
                        }
                    });
            });

        let border_x = screen.left() + width;
        ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::unique("contents_sidebar_border"),
        ))
        .line_segment(
            [egui::pos2(border_x, top), egui::pos2(border_x, bottom)],
            egui::Stroke::new(1.0, egui::Color32::from_rgb(0x3a, 0x3a, 0x3a)),
        );

        if close {
            self.show_chapters = false;
        }
        if let Some(chapter) = selected.and_then(|index| chapters.get(index)) {
            self.jump_to_chapter(chapter_position(chapter.target));
        }
    }

    fn settings_window(&mut self, ctx: &egui::Context) {
        if !self.show_settings {
            self.settings_speed_percent = None;
            self.settings_pronunciation = None;
            return;
        }
        let draft_speed = *self
            .settings_speed_percent
            .get_or_insert(self.speed_percent);
        let mut pronunciation_text = self
            .settings_pronunciation
            .get_or_insert_with(|| self.pronunciation_text.clone())
            .clone();

        let mut open = true;
        let mut close = false;
        let mut tab = self.settings_tab;
        let mut capture = None;
        let mut reset = None;
        let mut reset_all = false;
        let mut start_download = false;
        let slot = self.popups.slot(Popup::Settings);
        let (centre, placement) = popup_centre(*slot, true, ctx.current_pass_index() > 0);
        *slot = placement;
        if centre {
            ctx.request_discard("centre the settings window");
        }
        let mut save_threads = false;
        let mut save_playback = false;
        let mut apply_speed = false;
        let mut save_pronunciation = false;
        let mut reload_pronunciation = false;
        let reload_pronunciation_enabled = self.pronunciation_reload_enabled(&pronunciation_text);
        let mut clear_cache = false;
        let mut highlight = self.highlight;
        let mut save_highlight = false;
        let mut voice = self.voice.clone();
        let mut voice_input = self.voice_blend_input.clone();
        let mut speed = draft_speed;

        let store = self.model.clone();
        let job = self.download.as_ref().map(|download| download.state());
        let running = self
            .download
            .as_ref()
            .is_some_and(|download| download.running());
        let default_threads = crate::kokoro::default_intra_threads();
        let mut threads = self.inference_threads.unwrap_or(default_threads);
        let active_threads = self.active_threads;
        let real_time_factor = self
            .player
            .as_ref()
            .and_then(PlaybackPlayer::real_time_factor);
        let audio_cache_path = self
            .data
            .as_ref()
            .map(|data| data.audio_cache.display().to_string());
        let model_path = store
            .as_ref()
            .map(|store| store.root().display().to_string());
        let missing_assets = store.as_ref().map_or(0, |store| store.missing().len());

        centred_window(egui::Window::new("Settings"), centre, ctx)
            .open(&mut open)
            .collapsible(false)
            .show(ctx, |ui| {
                popup_body(ui);
                let body_height = ui.available_height();
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_min_width(120.0);
                        for (candidate, label) in [
                            (SettingsTab::Keybinds, "Keybinds"),
                            (SettingsTab::Help, "Help"),
                            (SettingsTab::Playback, "Playback"),
                            (SettingsTab::Pronunciation, "Pronunciation"),
                            (SettingsTab::Highlights, "Highlights"),
                            (SettingsTab::Model, "Model"),
                        ] {
                            if ui.selectable_label(tab == candidate, label).clicked() {
                                tab = candidate;
                            }
                        }
                    });
                    ui.separator();
                    ui.vertical(|ui| {
                        ui.set_width(ui.available_width());
                        egui::ScrollArea::vertical()
                            .id_salt("settings_body")
                            .auto_shrink([false, false])
                            .max_height(body_height)
                            .show(ui, |ui| match tab {
                                SettingsTab::Keybinds => {
                                    ui.label(
                                        "Click a binding, then press the new key. Escape cancels.",
                                    );
                                    if let Some(error) = &self.keybind_error {
                                        ui.colored_label(egui::Color32::RED, error);
                                    }
                                    egui::Grid::new("keybind_rows")
                                        .num_columns(3)
                                        .spacing([16.0, 5.0])
                                        .striped(true)
                                        .show(ui, |ui| {
                                            for action in Action::ALL {
                                                ui.label(action.label());
                                                let label = if self.capturing == Some(*action) {
                                                    "Press a key...".to_owned()
                                                } else {
                                                    self.keymap.binding(*action).label()
                                                };
                                                if ui
                                                    .add_sized(
                                                        [160.0, 22.0],
                                                        egui::Button::new(label),
                                                    )
                                                    .clicked()
                                                {
                                                    capture = Some(*action);
                                                }
                                                if ui.small_button("Reset").clicked() {
                                                    reset = Some(*action);
                                                }
                                                ui.end_row();
                                            }
                                        });
                                    if ui.button("Reset all").clicked() {
                                        reset_all = true;
                                    }
                                }
                                SettingsTab::Help => {
                                    ui.heading("How to use listentomyhomework");
                                    ui.label(
                                        "Open a document from the burger menu with Open, or \
                                         pick a recent file from Recents.",
                                    );
                                    ui.add_space(8.0);
                                    ui.label(
                                        "Put the cursor on a paragraph and press space or the \
                                         play button to listen from there. The spoken paragraph \
                                         and word are highlighted as audio plays.",
                                    );
                                    ui.add_space(8.0);
                                    ui.label(
                                        "Move with j and k for paragraphs, w and b for words, \
                                         g and G for the start and end. In a PDF, type a page \
                                         number before g or G to jump to that page. Use the \
                                         mouse wheel or the scrollbar to scroll.",
                                    );
                                    ui.add_space(8.0);
                                    ui.label(
                                        "Map unfamiliar names under Settings > Pronunciation so \
                                         they are spoken instead of spelled.",
                                    );
                                    ui.add_space(8.0);
                                    ui.label(
                                        "Use [ and ] for chapters, / to search, and m to \
                                         toggle a bookmark. Press c for the Contents \
                                         sidebar. Open the burger menu for Bookmarks, \
                                         Settings, and About.",
                                    );
                                    ui.add_space(8.0);
                                    ui.label(
                                        "Choose the voice and speed in Settings > Playback. \
                                         Change read-aloud colours in Settings > Highlights.",
                                    );
                                    ui.add_space(8.0);
                                    ui.label(
                                        "Every shortcut can be changed in Settings > Keybinds. \
                                         This Help tab stays a quick usage guide.",
                                    );
                                }

                                SettingsTab::Playback => {
                                    ui.heading("Voice");
                                    ui.label(format!("Active: {}", voice_label(&voice)));
                                    if ui
                                        .selectable_label(voice == DEFAULT_VOICE_BLEND, "Default")
                                        .on_hover_text("Eight-voice default blend")
                                        .clicked()
                                    {
                                        voice = DEFAULT_VOICE_BLEND.to_owned();
                                        save_playback = true;
                                    }
                                    for candidate in AVAILABLE_VOICES {
                                        if ui
                                            .selectable_label(voice == candidate, candidate)
                                            .clicked()
                                        {
                                            voice = (*candidate).to_owned();
                                            save_playback = true;
                                        }
                                    }
                                    ui.label("Custom blend");
                                    let response = ui.add(
                                        egui::TextEdit::singleline(&mut voice_input)
                                            .hint_text("af_heart(0.5)+am_onyx(0.5)"),
                                    );
                                    if ui.button("Apply blend").clicked()
                                        || (response.lost_focus()
                                            && ui
                                                .input(|input| input.key_pressed(egui::Key::Enter)))
                                    {
                                        match VoiceMix::parse(voice_input.trim()) {
                                            Ok(_) => {
                                                voice = voice_input.trim().to_owned();
                                                save_playback = true;
                                            }
                                            Err(error) => {
                                                self.error =
                                                    Some(format!("Invalid voice blend: {error}"));
                                            }
                                        }
                                    }

                                    ui.separator();
                                    ui.heading("Speed");
                                    let _ = ui.add(
                                        egui::Slider::new(
                                            &mut speed,
                                            SPEED_MIN_PERCENT..=SPEED_MAX_PERCENT,
                                        )
                                        .custom_formatter(|value, _| {
                                            format!("{:.2}x", value / 100.0)
                                        })
                                        .text("Playback speed"),
                                    );
                                    ui.horizontal(|ui| {
                                        if ui
                                            .add_enabled(
                                                speed != self.speed_percent,
                                                egui::Button::new("Apply"),
                                            )
                                            .clicked()
                                        {
                                            apply_speed = true;
                                        }
                                        ui.label(format!(
                                            "Current: {:.2}x",
                                            self.speed_percent as f64 / 100.0
                                        ));
                                    });
                                    ui.label(
                                    "Speed is synthesized by Kokoro; pitch stays natural because \
                                     no playback-time stretcher is used.",
                                );

                                    ui.separator();
                                    ui.heading("Cache and model");
                                    if let Some(path) = &audio_cache_path {
                                        ui.label(format!("Audio cache: {path}"));
                                    }
                                    if ui
                                        .button("Clear audio cache")
                                        .on_hover_text(
                                            "Removes synthesized audio only. Parsed text, models, \
                                         and bookmarks are kept.",
                                        )
                                        .clicked()
                                    {
                                        clear_cache = true;
                                    }
                                    if let Some(path) = &model_path {
                                        ui.label(format!("Model path: {path}"));
                                    }
                                    ui.label(if missing_assets == 0 {
                                        "Model status: ready".to_owned()
                                    } else {
                                        format!("Model status: {missing_assets} assets missing")
                                    });
                                    if let Some(rtf) = real_time_factor {
                                        ui.label(format!(
                                            "Real-time factor (last synthesis): {rtf:.2}x"
                                        ));
                                    } else {
                                        ui.label(
                                            "Real-time factor: not measured yet; play a paragraph.",
                                        );
                                    }
                                    if let Some(active) = active_threads {
                                        ui.label(format!(
                                            "Inference threads: {active} active, {} configured",
                                            threads
                                        ));
                                    } else {
                                        ui.label(format!(
                                        "Inference threads: {threads} configured, model not loaded"
                                    ));
                                    }
                                }
                                SettingsTab::Pronunciation => {
                                    ui.heading("Pronunciation");
                                    ui.label(
                                        "A name the dictionary does not know is spelled letter by \
                                         letter. Map it to a friendly respelling to speak it.",
                                    );
                                    ui.add(
                                        egui::TextEdit::multiline(&mut pronunciation_text)
                                            .desired_rows(8)
                                            .hint_text("nastenka = Nah-STEN-kuh")
                                            .code_editor(),
                                    );
                                    ui.label(
                                        "One `name = respelling` per line. Syllables split on `-`; \
                                         an uppercase letter marks the stressed syllable (a \
                                         name's leading capital is ignored), and the first \
                                         syllable is stressed when none is marked.",
                                    );
                                    ui.label(
                                        "Vowels: a ah air ar aw ay e ee eer er eye i o oh oo oor or \
                                         ow oy u uh ur. Consonants: b ch d dh f g h j k l m n ng p r \
                                         s sh t th v w y z zh. Example: Nah-STEN-kuh gives \
                                         nɑˈstɛnkə.",
                                    );
                                    ui.label(
                                        "A mapped name also overrides its capitalized dictionary \
                                         form, so `march` changes `March` too.",
                                    );
                                    if let Some(error) = &self.pronunciation_error {
                                        ui.colored_label(egui::Color32::RED, error);
                                    }
                                    ui.horizontal(|ui| {
                                        if ui
                                            .add_enabled(
                                                pronunciation_text != self.pronunciation_text,
                                                egui::Button::new("Save"),
                                            )
                                            .clicked()
                                        {
                                            save_pronunciation = true;
                                        }
                                        if ui
                                            .add_enabled(
                                                reload_pronunciation_enabled,
                                                egui::Button::new("Reload voice"),
                                            )
                                            .clicked()
                                        {
                                            reload_pronunciation = true;
                                        }
                                    });
                                    ui.label(
                                        "Save stores and applies changes now. Reload voice \
                                         reapplies the current map.",
                                    );
                                }
                                SettingsTab::Highlights => {
                                    ui.heading("Overlay colours");
                                    if ui
                                        .button("Reset to defaults")
                                        .on_hover_text(
                                            "Restores the blue palette and full opacity.",
                                        )
                                        .clicked()
                                    {
                                        highlight.reset();
                                        save_highlight = true;
                                    }
                                    ui.label("Colour");
                                    ui.horizontal_wrapped(|ui| {
                                        for swatch in HighlightPalette::ALL {
                                            let selected = highlight.palette == swatch;
                                            let (rect, response) = ui.allocate_exact_size(
                                                egui::vec2(28.0, 28.0),
                                                egui::Sense::click(),
                                            );
                                            let response = response.on_hover_text(swatch.name());
                                            response.widget_info(|| {
                                                egui::WidgetInfo::selected(
                                                    egui::Role::Button,
                                                    true,
                                                    selected,
                                                    swatch.name(),
                                                )
                                            });
                                            let fill = swatch.cursor().color32(1.0);
                                            let selected_stroke = egui::Stroke::new(
                                                2.0,
                                                ui.visuals().strong_text_color(),
                                            );
                                            let hover_stroke = egui::Stroke::new(
                                                1.0,
                                                ui.visuals().weak_text_color(),
                                            );
                                            let painter = ui.painter();
                                            painter.rect_filled(rect.shrink(3.0), 4.0, fill);
                                            if selected {
                                                painter.rect_stroke(
                                                    rect.shrink(1.0),
                                                    5.0,
                                                    selected_stroke,
                                                    egui::StrokeKind::Inside,
                                                );
                                            } else if response.hovered() {
                                                painter.rect_stroke(
                                                    rect.shrink(1.0),
                                                    5.0,
                                                    hover_stroke,
                                                    egui::StrokeKind::Inside,
                                                );
                                            }
                                            if response.clicked() {
                                                highlight.palette = swatch;
                                                save_highlight = true;
                                            }
                                        }
                                    });
                                    let response = ui.add(
                                        egui::Slider::new(&mut highlight.opacity, 0.05..=1.0)
                                            .text("Opacity")
                                            .custom_formatter(|value, _| {
                                                format!("{:.0}%", value * 100.0)
                                            }),
                                    );
                                    if response.changed() {
                                        save_highlight = true;
                                    }
                                    ui.separator();
                                    ui.label("Preview");
                                    let (rect, _) = ui.allocate_exact_size(
                                        egui::vec2(360.0, 90.0),
                                        egui::Sense::hover(),
                                    );
                                    ui.painter().rect_filled(
                                        rect,
                                        4.0,
                                        highlight.paragraph_color(),
                                    );
                                    ui.painter().rect_filled(
                                        egui::Rect::from_min_size(
                                            rect.left_top() + egui::vec2(12.0, 12.0),
                                            egui::vec2(150.0, 24.0),
                                        ),
                                        3.0,
                                        highlight.word_color(),
                                    );
                                    ui.painter().rect_stroke(
                                        egui::Rect::from_min_size(
                                            rect.left_bottom() + egui::vec2(12.0, -48.0),
                                            egui::vec2(180.0, 28.0),
                                        ),
                                        3.0,
                                        egui::Stroke::new(2.0, highlight.cursor_color()),
                                        egui::StrokeKind::Inside,
                                    );
                                    ui.label(
                                        "Colours and opacity apply immediately and persist across \
                                     relaunch.",
                                    );
                                }
                                SettingsTab::Model => {
                                    let Some(store) = &store else {
                                        ui.label("The app data directory is unavailable.");
                                        return;
                                    };

                                    if !store.present() {
                                        ui.colored_label(
                                            egui::Color32::RED,
                                            "Download the Kokoro model and voices before playing.",
                                        );
                                        ui.separator();
                                    }

                                    let ready = store.present() && !running;
                                    ui.label(format!("Model path: {}", store.root().display()));
                                    if ready {
                                        ui.label("Kokoro model and voice assets are ready.");
                                        ui.label(format!("License: {MODEL_LICENSE}"));
                                        ui.hyperlink_to(
                                            "License and provenance",
                                            MODEL_LICENSE_URL,
                                        );
                                    } else {
                                        ui.label(
                                        "Kokoro-82M ONNX (duration export) and the eight default \
                                         voice packs.",
                                    );
                                        ui.hyperlink_to(
                                            format!("License: {MODEL_LICENSE}"),
                                            MODEL_LICENSE_URL,
                                        );
                                        ui.label(format!(
                                            "Download size: {} (model {}, voices {})",
                                            megabytes(total_size()),
                                            megabytes(crate::model_assets::MODEL.size),
                                            megabytes(
                                                total_size() - crate::model_assets::MODEL.size
                                            ),
                                        ));
                                        ui.label("Nothing downloads until you choose Download.");

                                        if let Some(job) = &job {
                                            let progress = &job.progress;
                                            let fraction = if progress.overall_total == 0 {
                                                0.0
                                            } else {
                                                progress.overall_bytes as f32
                                                    / progress.overall_total as f32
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
                                                ui.label(
                                                "Downloaded files verified against their pinned \
                                                 SHA-256.",
                                            );
                                            }
                                        }

                                        if !running {
                                            let label =
                                                if job.as_ref().is_some_and(|job| job.finished) {
                                                    "Download again"
                                                } else {
                                                    "Download"
                                                };
                                            if ui.button(label).clicked() {
                                                start_download = true;
                                            }
                                        }
                                    }

                                    ui.separator();
                                    ui.heading("Performance");
                                    ui.label(format!(
                                        "Default: {default_threads} threads (physical cores minus \
                                     one for the UI and audio)."
                                    ));
                                    let presets = [25, 50, 75, 100].map(|percent| {
                                        (percent, thread_preset_count(default_threads, percent))
                                    });
                                    ui.horizontal_wrapped(|ui| {
                                        ui.label("Presets:");
                                        for (percent, count) in presets {
                                            if ui
                                                .selectable_label(
                                                    threads == count,
                                                    format!("{percent}% — {count} threads"),
                                                )
                                                .clicked()
                                            {
                                                threads = count;
                                                save_threads = true;
                                            }
                                        }
                                    });
                                    ui.collapsing("Advanced", |ui| {
                                        let mut custom_threads = threads.clamp(1, default_threads);
                                        ui.label(format!(
                                            "Custom override (1–{default_threads} threads):"
                                        ));
                                        let changed = ui
                                            .add(
                                                egui::Slider::new(
                                                    &mut custom_threads,
                                                    1..=default_threads,
                                                )
                                                .text("threads"),
                                            )
                                            .changed();
                                        if changed {
                                            threads = custom_threads;
                                            save_threads = true;
                                        }
                                    });
                                    let custom =
                                        !presets.iter().any(|(_, count)| *count == threads);
                                    ui.label(format!(
                                    "Configured: {threads} threads{}; default: {default_threads}.",
                                    if custom { " (custom)" } else { "" }
                                ));
                                    if let Some(active) = active_threads {
                                        ui.label(format!(
                                            "Active in this session: {active} threads"
                                        ));
                                    } else {
                                        ui.label("Active in this session: model not loaded");
                                    }
                                    if active_threads.is_some() {
                                        ui.label(
                                        "A thread change applies the next time the model loads.",
                                    );
                                    }

                                    if ready && ui.button("Close").clicked() {
                                        close = true;
                                    }
                                }
                            });
                    });
                });
            });

        let tab_changed = tab != self.settings_tab;
        self.settings_tab = tab;
        self.show_settings = open && !close;
        self.voice_blend_input = voice_input;

        if save_playback && voice != self.voice {
            self.set_voice(voice);
        }
        if apply_speed && let Some(next) = pending_speed(speed, self.speed_percent) {
            self.speed_percent = next;
            if let Some(player) = self.player.as_mut() {
                player.change_speed(next);
            }
            self.save_preferences();
        }
        if (save_pronunciation || reload_pronunciation)
            && let Some(normalized) = self.save_pronunciation_text(&pronunciation_text)
        {
            pronunciation_text = normalized;
        }
        self.settings_pronunciation = self.show_settings.then_some(pronunciation_text);
        self.settings_speed_percent = self.show_settings.then_some(speed);
        if save_highlight {
            self.highlight = highlight;
            self.save_preferences();
        }
        if clear_cache && let Some(data) = self.data.clone() {
            match AudioCache::from_app_data(&data).clear() {
                Ok(()) => self.notice = Some("Audio cache cleared.".to_owned()),
                Err(error) => self.error = Some(format!("Cannot clear audio cache: {error}")),
            }
        }

        if !self.show_settings || (tab_changed && tab != SettingsTab::Keybinds) {
            self.capturing = None;
            self.keybind_error = None;
        }
        if let Some(action) = capture {
            self.capturing = Some(action);
            self.keybind_error = None;
        }
        if let Some(action) = reset {
            self.keymap.reset(action);
            self.keybind_error = None;
            self.save_keymap();
        }
        if reset_all {
            self.keymap.reset_all();
            self.capturing = None;
            self.keybind_error = None;
            self.save_keymap();
        }

        if save_threads && let Some(library) = &self.library {
            match library.set_inference_threads(threads) {
                Ok(()) => self.inference_threads = Some(threads),
                Err(error) => {
                    self.error = Some(format!("Cannot save settings: {error}"));
                }
            }
        }

        if start_download && let Some(store) = &self.model {
            self.download = Some(DownloadJob::start(store.clone()));
        }

        if running {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }

    /// Click-to-play target: move the browse cursor to the clicked paragraph or
    /// word, then start that paragraph at the target.
    fn play_from(&mut self, paragraph: usize, word_index: Option<usize>) {
        if self.file_load_active() {
            return;
        }
        self.reading.set_cursor(paragraph, word_index);
        self.start_playback();
    }

    /// Previous/next playbar target. While audio is active the adjacent
    /// paragraph is relative to the spoken paragraph; otherwise it follows the
    /// browse cursor.
    fn move_playback_to_adjacent_paragraph(&mut self, delta: isize) {
        let count = self.paragraph_count();
        let current = self
            .player
            .as_ref()
            .and_then(PlaybackPlayer::highlight)
            .map(|position| position.paragraph)
            .or_else(|| self.reading.browse_cursor());
        let Some(current) = current else {
            return;
        };
        let Some(target) = adjacent_paragraph(current, delta, count) else {
            return;
        };
        self.follow_direction = if delta < 0 { -1 } else { 1 };
        self.play_from(target, None);
    }

    fn toggle_playback(&mut self) {
        if self.player_load_pending() || self.start_spinner_visible() {
            return;
        }
        if self.player.as_mut().is_some_and(PlaybackPlayer::toggle) {
            return;
        }

        self.start_playback();
    }

    fn reading_view(&mut self, ui: &mut egui::Ui) {
        if self
            .current
            .as_ref()
            .and_then(|open| open.content.as_ref())
            .and_then(|document| document.pdf_view())
            .is_some()
        {
            self.pdf_reading_view(ui);
            return;
        }

        if self
            .current
            .as_ref()
            .and_then(|open| open.content.as_ref())
            .and_then(|document| document.epub_view())
            .is_some()
        {
            self.epub_reading_view(ui);
            return;
        }

        let count = self.paragraph_count();
        let mut scroll_request = self.perf_scroll.take().map_or_else(
            || self.handle_reading_input(ui, count),
            |offset| Some(ScrollRequest::Offset(offset)),
        );
        let highlight = self.player.as_ref().and_then(PlaybackPlayer::highlight);
        let Some(document) = self.current.as_ref().and_then(|open| open.content.as_ref()) else {
            return;
        };

        let paragraphs = document.paragraphs();
        let snap = self.document_input_active(ui.ctx())
            && self.keymap.action_pressed(ui.ctx(), Action::Snap);
        if snap {
            self.audio_follow = true;
            self.follow_suspended = false;
            self.reveal = active_reveal(
                highlight.as_ref(),
                self.reading.browse_cursor(),
                self.reading.word_cursor(),
                paragraphs,
                true,
            );
        } else if reading_wheel_scrolled(ui) {
            self.audio_follow = false;
            self.follow_suspended = true;
            self.reveal = None;
        }
        if self.audio_follow
            && let Some(position) = highlight.as_ref()
            && let Some(text) = paragraphs.get(position.paragraph)
        {
            let word = spoken_word_index(text, &position.source);
            self.reading.set_cursor(position.paragraph, word);
        }
        let reveal = self.reveal.clone();
        let document_title = self
            .current
            .as_ref()
            .map(|open| open.record.title.clone())
            .unwrap_or_default();
        let browse_cursor = self.reading.browse_cursor();
        let font_size = self.reading.font_size();
        let row_height = font_size * READER_LINE_HEIGHT;
        let (page_width, layout_width) = page_geometry(ui.available_width());
        let dark = self.reading.is_dark();
        let style = page_style(dark);
        let chapters = self.chapters().to_vec();
        let header = chapter_title_at(&chapters, browse_cursor)
            .map(str::to_owned)
            .unwrap_or(document_title);
        let search = self.search.clone();
        let mut selection = self.selection.clone();

        if let Some(edge) = self.line_edge.take()
            && let Some(cursor) = browse_cursor
            && let Some(paragraph) = paragraphs.get(cursor)
        {
            let job = reader_text_job(
                paragraph,
                font_size,
                style.text,
                (layout_width - 12.0).max(1.0),
                chapter_targets_paragraph(&chapters, cursor),
            );
            let galley = ui.painter().layout_job(job);
            let words = word_ranges(paragraph);
            if let Some(word) = line_edge_word(&galley, &words, self.reading.word_cursor(), edge) {
                self.reading.set_cursor(cursor, Some(word));
            }
        }
        let word_cursor = self.reading.word_cursor();

        let mut heights = std::mem::take(&mut self.paragraph_heights);
        sync_paragraph_heights(
            &mut heights,
            &mut self.layout_font_size,
            &mut self.layout_width,
            paragraphs,
            font_size,
            layout_width,
            row_height,
        );

        let offsets = paragraph_offsets(&heights);
        let total_height = match (offsets.last(), heights.last()) {
            (Some(top), Some(height)) => {
                top + height + READING_PADDING * 2.0 + PAGE_PADDING_Y * 2.0
            }
            _ => READING_PADDING * 2.0 + PAGE_PADDING_Y * 2.0,
        }
        .max(ui.available_height());

        if scroll_request.is_none()
            && !self.follow_suspended
            && reveal.is_none()
            && let Some(target) = active_reveal(
                highlight.as_ref(),
                browse_cursor,
                word_cursor,
                paragraphs,
                self.audio_follow,
            )
            && let (Some(&top), Some(&height)) =
                (offsets.get(target.paragraph), heights.get(target.paragraph))
            && let Some(paragraph) = paragraphs.get(target.paragraph)
        {
            let paragraph_top = top + READING_PADDING + PAGE_PADDING_Y;
            let word_box = target.range.and_then(|range| {
                let job = reader_text_job(
                    paragraph,
                    font_size,
                    style.text,
                    (layout_width - 12.0).max(1.0),
                    chapter_targets_paragraph(&chapters, target.paragraph),
                );
                let galley = ui.painter().layout_job(job);
                range_rect(word_rects(&galley, egui::Pos2::ZERO, range))
            });
            let (follow_top, follow_bottom) = word_box.map_or(
                (paragraph_top, paragraph_top + height.max(row_height)),
                |rect| {
                    (
                        paragraph_top + 6.0 + rect.top(),
                        paragraph_top + 6.0 + rect.bottom(),
                    )
                },
            );
            if let Some(offset) = follow_scroll(
                self.scroll_offset,
                ui.available_height(),
                follow_top,
                follow_bottom,
                self.follow_direction,
                total_height,
            ) {
                scroll_request = Some(ScrollRequest::Offset(offset));
            }
        }
        self.follow_direction = 0;

        let mut scroll = egui::ScrollArea::vertical()
            .id_salt("reading_view")
            .auto_shrink([false, false]);
        if self.file_load_active() {
            scroll = scroll.scroll_source(egui::containers::scroll_area::ScrollSource::NONE);
        }
        if let Some(request) = &scroll_request {
            let offset = match request {
                ScrollRequest::Offset(offset) => *offset,
                ScrollRequest::Bottom => total_height,
            };
            scroll = scroll.vertical_scroll_offset(offset);
        }

        let mut click_action = None;
        let mut measured = Vec::new();
        let mut reveal_rect = None;
        let mut reveal_seen = false;
        let output = scroll.show_viewport(ui, |ui, viewport| {
            ui.set_height(total_height);
            let origin = ui.max_rect().top();
            let card_left = ui.max_rect().left() + (ui.available_width() - page_width) / 2.0;
            let left = card_left + (page_width - layout_width) / 2.0;
            let card = egui::Rect::from_min_size(
                egui::pos2(card_left, origin),
                egui::vec2(page_width, total_height),
            );
            ui.painter().rect_filled(card, 0.0, style.fill);
            paint_page_header(ui.painter(), card, &header, style, font_size);
            let view_min = viewport.min.y - 200.0;
            let view_max = viewport.max.y + 200.0;
            let first = first_visible_paragraph(&offsets, &heights, view_min);
            let last = last_visible_paragraph(&offsets, view_max, count);

            for index in first..last {
                let paragraph = &paragraphs[index];
                let top = origin + offsets[index] + READING_PADDING + PAGE_PADDING_Y;
                let rect = egui::Rect::from_min_size(
                    egui::pos2(left, top),
                    egui::vec2(layout_width, heights[index]),
                );
                let selected = browse_cursor == Some(index);
                let words = word_ranges(paragraph);
                let word_range = selected
                    .then_some(word_cursor)
                    .flatten()
                    .and_then(|word| words.get(word).cloned());
                let accent = self.highlight.cursor_color_for(dark);
                let paragraph_color = self.highlight.paragraph_color_for(dark);
                let word_color = self.highlight.word_color_for(dark);
                let playback = highlight
                    .as_ref()
                    .filter(|highlight| highlight.paragraph == index);
                let playback_paragraph = playback.is_some();
                let playback_word = playback.map(|highlight| highlight.source.clone());
                let search_ranges = search.ranges_in(index).cloned().collect::<Vec<_>>();
                let active_search = search.active_range_in(index).cloned();
                let selection_range = selection
                    .as_ref()
                    .and_then(|selection| selection.range_in(index, paragraph.chars().count()));
                let frame = if selected && word_range.is_none() {
                    egui::Frame::NONE
                        .inner_margin(6)
                        .stroke(egui::Stroke::new(2.0, accent))
                } else {
                    egui::Frame::NONE.inner_margin(6)
                };
                let heading = chapter_targets_paragraph(&chapters, index);

                let frame_response =
                    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                        frame
                            .show(ui, |ui| {
                                ui.set_min_width(ui.available_width());
                                let text_color = style.text;
                                let job = reader_text_job(
                                    paragraph,
                                    font_size,
                                    text_color,
                                    ui.available_width(),
                                    heading,
                                );
                                let galley = ui.painter().layout_job(job);
                                let size = egui::vec2(ui.available_width(), galley.size().y);
                                let (text_rect, response) =
                                    ui.allocate_exact_size(size, egui::Sense::click());

                                if let Some(target) =
                                    reveal.as_ref().filter(|target| target.paragraph == index)
                                {
                                    reveal_rect = Some(
                                        target
                                            .range
                                            .as_ref()
                                            .and_then(|range| {
                                                range_rect(word_rects(
                                                    &galley,
                                                    text_rect.min,
                                                    range.clone(),
                                                ))
                                            })
                                            .unwrap_or(text_rect),
                                    );
                                    reveal_seen = true;
                                }

                                if playback_paragraph {
                                    ui.painter().rect_filled(
                                        text_rect.expand(4.0),
                                        4.0,
                                        paragraph_color,
                                    );
                                }

                                if let Some(range) = playback_word {
                                    for rect in word_rects(&galley, text_rect.min, range) {
                                        ui.painter().rect_filled(rect.expand(1.0), 2.0, word_color);
                                    }
                                }

                                if let Some(range) = &selection_range {
                                    for rect in word_rects(&galley, text_rect.min, range.clone()) {
                                        ui.painter().rect_filled(
                                            rect,
                                            1.0,
                                            ui.visuals().selection.bg_fill,
                                        );
                                    }
                                }
                                for range in &search_ranges {
                                    let active = active_search.as_ref() == Some(range);
                                    for rect in word_rects(&galley, text_rect.min, range.clone()) {
                                        ui.painter().rect_filled(
                                            rect,
                                            1.0,
                                            search_highlight(active),
                                        );
                                    }
                                }

                                ui.painter()
                                    .galley(text_rect.min, galley.clone(), text_color);

                                if let Some(range) = word_range {
                                    for outline in word_rects(&galley, text_rect.min, range) {
                                        ui.painter().rect_stroke(
                                            outline.expand(2.0),
                                            0,
                                            egui::Stroke::new(1.5, accent),
                                            egui::StrokeKind::Inside,
                                        );
                                    }
                                }

                                let hit = ui.interact(
                                    text_rect.expand2(egui::vec2(0.0, 4.0)),
                                    response.id.with("paragraph_hit"),
                                    egui::Sense::click_and_drag(),
                                );

                                if hit.drag_started()
                                    && let Some(position) = hit.interact_pointer_pos()
                                {
                                    surrender_text_focus(ui);
                                    self.audio_follow = false;
                                    selection = Some(TextSelection::new(TextPosition::new(
                                        index,
                                        char_at(&galley, position, text_rect.min),
                                    )));
                                } else if hit.dragged()
                                    && let Some(position) = hit.interact_pointer_pos()
                                    && let Some(current) = selection.as_mut()
                                {
                                    current.update(TextPosition::new(
                                        index,
                                        char_at(&galley, position, text_rect.min),
                                    ));
                                }

                                if let Some(position) = hit.hover_pos()
                                    && let Some(word) =
                                        word_at(&galley, &words, position, text_rect.min)
                                {
                                    for outline in
                                        word_rects(&galley, text_rect.min, words[word].clone())
                                    {
                                        ui.painter().rect_stroke(
                                            outline.expand(1.0),
                                            1.0,
                                            egui::Stroke::new(1.0, accent.gamma_multiply(0.5)),
                                            egui::StrokeKind::Inside,
                                        );
                                    }
                                }

                                if hit.clicked()
                                    && let Some(position) = hit.interact_pointer_pos()
                                {
                                    selection = None;
                                    click_action = Some((
                                        index,
                                        word_at(&galley, &words, position, text_rect.min),
                                    ));
                                }

                                response
                            })
                            .inner
                    });

                measured.push((index, frame_response.inner.rect.height().max(row_height)));
            }

            if let Some(target) = &reveal
                && !reveal_seen
                && let Some(&top) = offsets.get(target.paragraph)
            {
                let rect = egui::Rect::from_min_size(
                    egui::pos2(left, origin + top + READING_PADDING + PAGE_PADDING_Y),
                    egui::vec2(layout_width, heights[target.paragraph].max(row_height)),
                );
                ui.scroll_to_rect(rect, Some(egui::Align::Center));
            }
        });

        for (index, height) in measured {
            heights[index] = height;
        }
        self.paragraph_heights = heights;
        self.selection = selection;
        self.scroll_offset = output.state.unclamped_offset().y;

        if let Some(rect) = reveal_rect {
            centre_scroll(ui, rect);
            self.reveal = None;
        }

        if let Some((paragraph, word)) = click_action {
            self.play_from(paragraph, word);
        }
    }

    fn epub_reading_view(&mut self, ui: &mut egui::Ui) {
        let count = self.paragraph_count();
        let mut scroll_request = self.perf_scroll.take().map_or_else(
            || self.handle_reading_input(ui, count),
            |offset| Some(ScrollRequest::Offset(offset)),
        );
        let Some(epub) = self
            .current
            .as_ref()
            .and_then(|open| open.content.as_ref())
            .and_then(|document| document.epub_view())
        else {
            return;
        };

        let highlight = self.player.as_ref().and_then(PlaybackPlayer::highlight);
        let snap = self.document_input_active(ui.ctx())
            && self.keymap.action_pressed(ui.ctx(), Action::Snap);
        if snap {
            self.audio_follow = true;
            self.follow_suspended = false;
            self.reveal = active_reveal(
                highlight.as_ref(),
                self.reading.browse_cursor(),
                self.reading.word_cursor(),
                epub.paragraphs(),
                true,
            );
        } else if reading_wheel_scrolled(ui) {
            self.audio_follow = false;
            self.follow_suspended = true;
            self.reveal = None;
        }
        if self.audio_follow
            && let Some(position) = highlight.as_ref()
            && let Some(text) = epub.paragraphs().get(position.paragraph)
        {
            let word = spoken_word_index(text, &position.source);
            self.reading.set_cursor(position.paragraph, word);
        }
        let reveal = self.reveal.clone();

        let blocks = epub.blocks();
        let document_title = self
            .current
            .as_ref()
            .map(|open| open.record.title.clone())
            .unwrap_or_default();
        let browse_cursor = self.reading.browse_cursor();
        let font_size = self.reading.font_size();
        let row_height = font_size * READER_LINE_HEIGHT;
        let (page_width, layout_width) = page_geometry(ui.available_width());
        let dark = self.reading.is_dark();
        let style = page_style(dark);
        let chapters = self.chapters().to_vec();
        let header = chapter_title_at(&chapters, browse_cursor)
            .map(str::to_owned)
            .unwrap_or(document_title);
        let search = self.search.clone();
        let mut selection = self.selection.clone();
        let highlight_settings = self.highlight;

        if let Some(edge) = self.line_edge.take()
            && let Some(cursor) = browse_cursor
            && let Some(block) = blocks.iter().find(|block| block.paragraph == Some(cursor))
            && let Some(text) = block.kind.display_text()
        {
            let size = epub_block_font_size(block, font_size);
            let (_, _, left, right) = epub_block_padding(block);
            let indent = epub_block_indent(block);
            let text_width = (layout_width - left - right - indent).max(1.0);
            let Some(job) = epub_block_job(ui, block, size, text_width, style) else {
                return;
            };
            let galley = ui.painter().layout_job(job);
            let words = word_ranges(&text);
            if let Some(word) = line_edge_word(&galley, &words, self.reading.word_cursor(), edge) {
                self.reading.set_cursor(cursor, Some(word));
            }
        }
        let word_cursor = self.reading.word_cursor();

        let mut heights = std::mem::take(&mut self.epub_block_heights);
        sync_epub_block_heights(
            &mut heights,
            &mut self.epub_layout_font_size,
            &mut self.epub_layout_width,
            blocks,
            font_size,
            layout_width,
            row_height,
        );

        let offsets = paragraph_offsets(&heights);
        let total_height = match (offsets.last(), heights.last()) {
            (Some(top), Some(height)) => {
                top + height + READING_PADDING * 2.0 + PAGE_PADDING_Y * 2.0
            }
            _ => READING_PADDING * 2.0 + PAGE_PADDING_Y * 2.0,
        }
        .max(ui.available_height());

        if scroll_request.is_none()
            && !self.follow_suspended
            && reveal.is_none()
            && let Some(target) = active_reveal(
                highlight.as_ref(),
                browse_cursor,
                word_cursor,
                epub.paragraphs(),
                self.audio_follow,
            )
            && let Some(index) = blocks
                .iter()
                .position(|block| block.paragraph == Some(target.paragraph))
            && let (Some(&top), Some(&height)) = (offsets.get(index), heights.get(index))
        {
            let block = &blocks[index];
            let block_top = top + READING_PADDING + PAGE_PADDING_Y;
            let size = epub_block_font_size(block, font_size);
            let (pad_top, _, left, right) = epub_block_padding(block);
            let indent = epub_block_indent(block);
            let text_width = (layout_width - left - right - indent).max(1.0);
            let word_box = target.range.and_then(|range| {
                let job = epub_block_job(ui, block, size, text_width, style)?;
                let galley = ui.painter().layout_job(job);
                range_rect(word_rects(&galley, egui::Pos2::ZERO, range))
            });
            let (follow_top, follow_bottom) =
                word_box.map_or((block_top, block_top + height.max(row_height)), |rect| {
                    (
                        block_top + pad_top + rect.top(),
                        block_top + pad_top + rect.bottom(),
                    )
                });
            if let Some(offset) = follow_scroll(
                self.scroll_offset,
                ui.available_height(),
                follow_top,
                follow_bottom,
                self.follow_direction,
                total_height,
            ) {
                scroll_request = Some(ScrollRequest::Offset(offset));
            }
        }
        self.follow_direction = 0;

        let mut scroll = egui::ScrollArea::vertical()
            .id_salt("epub_reading_view")
            .auto_shrink([false, false]);
        if self.file_load_active() {
            scroll = scroll.scroll_source(egui::containers::scroll_area::ScrollSource::NONE);
        }
        if let Some(request) = &scroll_request {
            let offset = match request {
                ScrollRequest::Offset(offset) => *offset,
                ScrollRequest::Bottom => total_height,
            };
            scroll = scroll.vertical_scroll_offset(offset);
        }

        let mut click_action = None;
        let mut measured = Vec::new();
        let mut reveal_rect = None;
        let mut reveal_seen = false;
        let output = scroll.show_viewport(ui, |ui, viewport| {
            ui.set_height(total_height);
            let origin = ui.max_rect().top();
            let card_left = ui.max_rect().left() + (ui.available_width() - page_width) / 2.0;
            let left = card_left + (page_width - layout_width) / 2.0;
            let card = egui::Rect::from_min_size(
                egui::pos2(card_left, origin),
                egui::vec2(page_width, total_height),
            );
            ui.painter().rect_filled(card, 0.0, style.fill);
            paint_page_header(ui.painter(), card, &header, style, font_size);
            let view_min = viewport.min.y - 200.0;
            let view_max = viewport.max.y + 200.0;
            let first = first_visible_paragraph(&offsets, &heights, view_min);
            let last = last_visible_paragraph(&offsets, view_max, blocks.len());

            for index in first..last {
                let block = &blocks[index];
                let selected = block.paragraph == browse_cursor;
                let display = block.kind.display_text();
                let words = display.as_deref().map(word_ranges).unwrap_or_default();
                let word_range = selected
                    .then_some(word_cursor)
                    .flatten()
                    .and_then(|word| words.get(word).cloned());
                let playback = highlight
                    .as_ref()
                    .filter(|highlight| block.paragraph == Some(highlight.paragraph));
                let playback_word = playback
                    .map(|highlight| highlight.source.clone())
                    .filter(|range| !range.is_empty());
                let top = origin + offsets[index] + READING_PADDING + PAGE_PADDING_Y;
                let rect = egui::Rect::from_min_size(
                    egui::pos2(left, top),
                    egui::vec2(layout_width, heights[index]),
                );
                let block_chars = display
                    .as_deref()
                    .map(|text| text.chars().count())
                    .unwrap_or(0);
                let selection_range = block.paragraph.and_then(|paragraph| {
                    selection
                        .as_ref()
                        .and_then(|selection| selection.range_in(paragraph, block_chars))
                });
                let search_ranges = block
                    .paragraph
                    .map(|paragraph| search.ranges_in(paragraph).cloned().collect::<Vec<_>>())
                    .unwrap_or_default();
                let active_search = block
                    .paragraph
                    .and_then(|paragraph| search.active_range_in(paragraph).cloned());
                let painted = paint_epub_block(
                    ui,
                    block,
                    rect,
                    font_size,
                    selected,
                    style,
                    EpubHighlights {
                        browse_word: word_range,
                        playback_paragraph: playback.is_some(),
                        playback_word,
                        selection: selection_range,
                        search: search_ranges,
                        active_search,
                        paragraph_color: highlight_settings.paragraph_color_for(dark),
                        word_color: highlight_settings.word_color_for(dark),
                        cursor_color: highlight_settings.cursor_color_for(dark),
                    },
                );

                let hit = ui.interact(
                    painted.rect.expand2(egui::vec2(0.0, 4.0)),
                    ui.scope_id().with(("epub_block", index)),
                    egui::Sense::click_and_drag(),
                );
                if hit.drag_started()
                    && let Some(paragraph) = block.paragraph
                    && let Some(position) = hit.interact_pointer_pos()
                    && let Some((galley, text_pos)) = &painted.text
                {
                    surrender_text_focus(ui);
                    self.audio_follow = false;
                    selection = Some(TextSelection::new(TextPosition::new(
                        paragraph,
                        char_at(galley, position, *text_pos),
                    )));
                } else if hit.dragged()
                    && let Some(paragraph) = block.paragraph
                    && let Some(position) = hit.interact_pointer_pos()
                    && let Some(current) = selection.as_mut()
                    && let Some((galley, text_pos)) = &painted.text
                {
                    current.update(TextPosition::new(
                        paragraph,
                        char_at(galley, position, *text_pos),
                    ));
                }
                if let Some(position) = hit.hover_pos()
                    && let Some((galley, text_pos)) = &painted.text
                    && let Some(word) = word_at(galley, &words, position, *text_pos)
                {
                    for outline in word_rects(galley, *text_pos, words[word].clone()) {
                        ui.painter().rect_stroke(
                            outline.expand(1.0),
                            1.0,
                            egui::Stroke::new(1.0, highlight_settings.cursor_color_for(dark)),
                            egui::StrokeKind::Inside,
                        );
                    }
                }
                if hit.clicked()
                    && let Some(paragraph) = block.paragraph
                    && let Some(position) = hit.interact_pointer_pos()
                {
                    selection = None;
                    click_action = Some((paragraph, word_at_position(&painted, &words, position)));
                }

                if let Some(target) = reveal
                    .as_ref()
                    .filter(|target| block.paragraph == Some(target.paragraph))
                {
                    let band = target.range.as_ref().and_then(|range| {
                        painted.text.as_ref().and_then(|(galley, text_pos)| {
                            range_rect(word_rects(galley, *text_pos, range.clone()))
                        })
                    });
                    reveal_rect = Some(band.unwrap_or(painted.rect));
                    reveal_seen = true;
                }
                measured.push((index, painted.rect.height()));
            }

            if let Some(target) = &reveal
                && !reveal_seen
                && let Some(index) = blocks
                    .iter()
                    .position(|block| block.paragraph == Some(target.paragraph))
            {
                let rect = egui::Rect::from_min_size(
                    egui::pos2(
                        left,
                        origin + offsets[index] + READING_PADDING + PAGE_PADDING_Y,
                    ),
                    egui::vec2(layout_width, heights[index].max(row_height)),
                );
                ui.scroll_to_rect(rect, Some(egui::Align::Center));
            }
        });

        for (index, height) in measured {
            heights[index] = height;
        }
        self.epub_block_heights = heights;
        self.selection = selection;
        self.scroll_offset = output.state.unclamped_offset().y;

        if let Some(rect) = reveal_rect {
            centre_scroll(ui, rect);
            self.reveal = None;
        }

        if let Some((paragraph, word)) = click_action {
            self.play_from(paragraph, word);
        }
    }

    fn pdf_reading_view(&mut self, ui: &mut egui::Ui) {
        let count = self.paragraph_count();
        let mut scroll_request = self.perf_scroll.take().map_or_else(
            || self.handle_reading_input(ui, count),
            |offset| Some(ScrollRequest::Offset(offset)),
        );
        let highlight = self.player.as_ref().and_then(PlaybackPlayer::highlight);
        let zoom = self.reading.zoom();
        let (card_width, _) = page_geometry(ui.available_width());
        let page_width = (card_width * zoom).max(1.0);
        let dark = self.reading.is_dark();
        let style = page_style(dark);
        let viewport_height = ui.available_height();
        let reveal_page = self.pdf_reveal_page.take();
        let last_page = {
            let Some(pdf) = self
                .current
                .as_ref()
                .and_then(|open| open.content.as_ref())
                .and_then(|document| document.pdf_view())
            else {
                return;
            };
            let pages = pdf.pages();
            let reveal_page = reveal_page.filter(|&page| page < pages.len());
            let page_heights = pdf_page_heights(pages, page_width);
            let offsets = page_offsets(&page_heights);
            if let Some(page) = reveal_page
                && scroll_request.is_none()
                && let Some(offset) = page_scroll_offset(&offsets, page)
            {
                scroll_request = Some(ScrollRequest::Offset(offset));
            }
            reveal_page.unwrap_or_else(|| match &scroll_request {
                Some(ScrollRequest::Bottom) => pages.len().saturating_sub(1),
                Some(ScrollRequest::Offset(offset)) => {
                    last_visible_paragraph(&offsets, *offset + viewport_height + 200.0, pages.len())
                        .saturating_sub(1)
                }
                None => last_visible_paragraph(
                    &offsets,
                    self.scroll_offset + viewport_height + 200.0,
                    pages.len(),
                )
                .saturating_sub(1),
            })
        };
        let extraction = self
            .current
            .as_mut()
            .and_then(|open| open.content.as_mut())
            .and_then(|document| document.pdf_view_mut())
            .map_or(Ok(()), |pdf| pdf.ensure_through(last_page));
        if let Err(error) = extraction {
            self.error = Some(error.to_string());
        }
        if matches!(&scroll_request, Some(ScrollRequest::Bottom)) {
            let count = self.paragraph_count();
            self.reading.move_to_last(count);
        }

        let Some(pdf) = self
            .current
            .as_ref()
            .and_then(|open| open.content.as_ref())
            .and_then(|document| document.pdf_view())
        else {
            return;
        };

        let browse_cursor = self.reading.browse_cursor();
        if let Some(edge) = self.line_edge.take()
            && let Some(cursor) = browse_cursor
            && let Some(word) = pdf_line_edge_word(pdf, cursor, self.reading.word_cursor(), edge)
        {
            self.reading.set_cursor(cursor, Some(word));
        }
        let word_cursor = self.reading.word_cursor();
        let snap = self.document_input_active(ui.ctx())
            && self.keymap.action_pressed(ui.ctx(), Action::Snap);
        if snap {
            self.audio_follow = true;
            self.follow_suspended = false;
            self.reveal = active_reveal(
                highlight.as_ref(),
                browse_cursor,
                word_cursor,
                pdf.paragraphs(),
                true,
            );
        } else if reading_wheel_scrolled(ui) {
            self.audio_follow = false;
            self.follow_suspended = true;
            self.reveal = None;
            self.pdf_page_override = None;
        }
        if self.audio_follow
            && let Some(position) = highlight.as_ref()
            && let Some(text) = pdf.paragraphs().get(position.paragraph)
        {
            let word = spoken_word_index(text, &position.source);
            self.reading.set_cursor(position.paragraph, word);
        }
        let browse_cursor = self.reading.browse_cursor();
        let word_cursor = self.reading.word_cursor();
        let reveal = self.reveal.clone();
        let search = self.search.clone();
        let mut selection = self.selection.clone();
        let highlight_settings = self.highlight;
        let pages = pdf.pages();
        let page_heights = pdf_page_heights(pages, page_width);
        let offsets = page_offsets(&page_heights);
        let total_height = match (offsets.last(), page_heights.last()) {
            (Some(top), Some(height)) => {
                top + height + READING_PADDING * 2.0 + PAGE_PADDING_Y * 2.0
            }
            _ => READING_PADDING * 2.0 + PAGE_PADDING_Y * 2.0,
        }
        .max(viewport_height);

        if scroll_request.is_none()
            && !self.follow_suspended
            && reveal.is_none()
            && let Some(target) = active_reveal(
                highlight.as_ref(),
                browse_cursor,
                word_cursor,
                pdf.paragraphs(),
                self.audio_follow,
            )
            && let Some(page_index) = pdf.page_of_paragraph(target.paragraph)
            && let (Some(&top), Some(&height)) =
                (offsets.get(page_index), page_heights.get(page_index))
        {
            let page = &pages[page_index];
            let page_rect = egui::Rect::from_min_size(
                egui::pos2(0.0, top + READING_PADDING + PAGE_PADDING_Y),
                egui::vec2(page_width, height),
            );
            let scale = if page.width > 0.0 {
                page_width / page.width
            } else {
                1.0
            };
            let band = target
                .range
                .as_ref()
                .and_then(|range| {
                    pdf_char_band(
                        page,
                        page_rect,
                        scale,
                        pdf.paragraph_sources(target.paragraph),
                        range.clone(),
                    )
                })
                .or_else(|| {
                    page.paragraphs
                        .iter()
                        .find(|paragraph| paragraph.paragraph == target.paragraph)
                        .and_then(|paragraph| {
                            pdf_lines_band(page, page_rect, scale, &paragraph.lines)
                        })
                });
            let (follow_top, follow_bottom) = band
                .map_or((page_rect.top(), page_rect.bottom()), |rect| {
                    (rect.top(), rect.bottom())
                });
            if let Some(offset) = follow_scroll(
                self.scroll_offset,
                viewport_height,
                follow_top,
                follow_bottom,
                self.follow_direction,
                total_height,
            ) {
                scroll_request = Some(ScrollRequest::Offset(offset));
            }
        }
        self.follow_direction = 0;

        let content_width = (page_width + READING_PADDING * 2.0).max(ui.available_width());
        let page_left = ((content_width - page_width) / 2.0).max(0.0);
        let accent = highlight_settings.cursor_color_for(dark);

        if !pdf.has_text() {
            ui.heading("No text found");
            ui.label(
                "This PDF has no extractable text layer. Scanned pages are not OCR'd in v1; \
                 open a text-based PDF or another document.",
            );
            ui.separator();
        }

        let target_width = (page_width * ui.ctx().pixels_per_point())
            .round()
            .clamp(1.0, 4096.0) as u32;
        if self.pdf_texture_width != 0.0
            && (self.pdf_texture_width - target_width as f32).abs() > 1.0
        {
            self.pdf_textures.clear();
        }
        self.pdf_texture_width = target_width as f32;
        let mut textures = std::mem::take(&mut self.pdf_textures);
        let mut scroll = egui::ScrollArea::both()
            .id_salt("reading_view")
            .auto_shrink([false, false]);
        if self.file_load_active() {
            scroll = scroll.scroll_source(egui::containers::scroll_area::ScrollSource::NONE);
        }
        if let Some(request) = &scroll_request {
            let offset = match request {
                ScrollRequest::Offset(offset) => *offset,
                ScrollRequest::Bottom => total_height,
            };
            scroll = scroll.vertical_scroll_offset(offset);
        }

        let mut click_action = None;
        let mut reveal_rect = None;
        let mut reveal_seen = false;
        let output = scroll.show_viewport(ui, |ui, viewport| {
            ui.set_width(content_width);
            ui.set_height(total_height);
            let origin = ui.max_rect().top();
            let card_left = ui.max_rect().left() + page_left;
            let card = egui::Rect::from_min_size(
                egui::pos2(card_left, origin),
                egui::vec2(page_width, total_height),
            );
            ui.painter().rect_filled(card, 0.0, style.fill);
            let view_min = viewport.min.y - 200.0;
            let view_max = viewport.max.y + 200.0;
            let first = first_visible_paragraph(&offsets, &page_heights, view_min);
            let last = last_visible_paragraph(&offsets, view_max, pages.len());

            for page in &pages[first..last] {
                let top = origin + offsets[page.index] + READING_PADDING + PAGE_PADDING_Y;
                let page_rect = egui::Rect::from_min_size(
                    egui::pos2(ui.max_rect().left() + page_left, top),
                    egui::vec2(page_width, page_heights[page.index]),
                );
                let scale = if page.width > 0.0 {
                    page_width / page.width
                } else {
                    1.0
                };
                ui.painter().rect_filled(page_rect, 0.0, style.fill);
                if page.index + 1 < pages.len() {
                    paint_page_break(
                        ui.painter(),
                        page_rect.bottom() + PDF_PAGE_GAP / 2.0,
                        page_rect.center().x,
                        page.index + 1,
                        style,
                    );
                }

                // Rasterize only pages that are on screen and cache the
                // texture. The PDFium image keeps the source fonts, spacing,
                // and line positions; text below is an invisible hit layer.
                let texture = textures.entry(page.index).or_insert_with(|| {
                    let (width, height, mut rgba) =
                        match pdf.render_page_image(page.index, target_width) {
                            Some(image) => (image.width, image.height, image.rgba),
                            None => (1, 1, vec![255, 255, 255, 255]),
                        };
                    if dark {
                        remap_page_to_dark(&mut rgba);
                    }
                    let pixels = egui::ColorImage::from_rgba_unmultiplied(
                        [width as usize, height as usize],
                        &rgba,
                    );
                    ui.ctx().load_texture(
                        format!("pdf-page-{}", page.index),
                        pixels,
                        egui::TextureOptions::LINEAR,
                    )
                });
                ui.painter().image(
                    texture.id(),
                    page_rect,
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    egui::Color32::WHITE,
                );
                paint_pdf_page_header(ui.painter(), page_rect, page.index, style);

                for page_paragraph in &page.paragraphs {
                    let paragraph = page_paragraph.paragraph;
                    let selected = browse_cursor == Some(paragraph);
                    let playback = highlight
                        .as_ref()
                        .filter(|highlight| highlight.paragraph == paragraph);

                    if playback.is_some() {
                        paint_paragraph_highlight(
                            ui.painter(),
                            page,
                            page_rect,
                            scale,
                            &page_paragraph.lines,
                            highlight_settings.pdf_paragraph_color(dark),
                        );
                    }

                    let text = pdf.paragraphs().get(paragraph).map(String::as_str);
                    let words = text.map(word_ranges).unwrap_or_default();
                    let word_range = selected
                        .then_some(word_cursor)
                        .flatten()
                        .and_then(|word| words.get(word).cloned());
                    let playback_range = playback.map(|highlight| highlight.source.clone());

                    for range in [word_range.clone(), playback_range].into_iter().flatten() {
                        paint_word_highlight(
                            ui.painter(),
                            page,
                            page_rect,
                            scale,
                            pdf.paragraph_sources(paragraph),
                            range,
                            highlight_settings.pdf_word_color(dark),
                        );
                    }

                    if let Some(range) = selection.as_ref().and_then(|selection| {
                        selection.range_in(
                            paragraph,
                            text.map(|text| text.chars().count()).unwrap_or(0),
                        )
                    }) {
                        paint_char_range(
                            ui.painter(),
                            page,
                            page_rect,
                            scale,
                            pdf.paragraph_sources(paragraph),
                            range,
                            ui.visuals().selection.bg_fill,
                        );
                    }
                    for range in search.ranges_in(paragraph) {
                        let active = search.active_range_in(paragraph) == Some(range);
                        paint_char_range(
                            ui.painter(),
                            page,
                            page_rect,
                            scale,
                            pdf.paragraph_sources(paragraph),
                            range.clone(),
                            search_highlight(active),
                        );
                    }

                    if selected {
                        paint_paragraph_cursor(
                            ui.painter(),
                            page,
                            page_rect,
                            scale,
                            &page_paragraph.lines,
                            accent,
                        );
                    }

                    if let Some(target) = reveal
                        .as_ref()
                        .filter(|target| target.paragraph == paragraph)
                    {
                        let band = target.range.as_ref().and_then(|range| {
                            pdf_char_band(
                                page,
                                page_rect,
                                scale,
                                pdf.paragraph_sources(paragraph),
                                range.clone(),
                            )
                        });
                        reveal_rect = Some(
                            band.or_else(|| {
                                pdf_lines_band(page, page_rect, scale, &page_paragraph.lines)
                            })
                            .unwrap_or(page_rect),
                        );
                        reveal_seen = true;
                    }
                }

                if page.is_scanned() {
                    let band = egui::Rect::from_center_size(
                        page_rect.center(),
                        egui::vec2(page_rect.width() * 0.7, 32.0),
                    );
                    ui.painter().rect_filled(
                        band,
                        4.0,
                        egui::Color32::from_rgba_unmultiplied(255, 255, 255, 220),
                    );
                    ui.painter().text(
                        band.center(),
                        egui::Align2::CENTER_CENTER,
                        "No text on this page",
                        egui::FontId::proportional(16.0),
                        egui::Color32::BLACK,
                    );
                }

                let response = ui.interact(
                    page_rect,
                    ui.scope_id().with(("pdf_page", page.index)),
                    egui::Sense::click_and_drag(),
                );
                if response.drag_started()
                    && let Some(position) = response.interact_pointer_pos()
                    && let Some((paragraph, character)) =
                        pdf_char_target(pdf, page, page_rect, scale, position)
                {
                    surrender_text_focus(ui);
                    self.audio_follow = false;
                    selection = Some(TextSelection::new(TextPosition::new(paragraph, character)));
                } else if response.dragged()
                    && let Some(position) = response.interact_pointer_pos()
                    && let Some(current) = selection.as_mut()
                    && let Some((paragraph, character)) =
                        pdf_char_target(pdf, page, page_rect, scale, position)
                {
                    current.update(TextPosition::new(paragraph, character));
                }
                if response.clicked()
                    && let Some(position) = response.interact_pointer_pos()
                {
                    selection = None;
                    click_action = pdf_click_target(pdf, page, page_rect, scale, position);
                }
            }

            if let Some(target) = &reveal
                && !reveal_seen
                && let Some(page_index) = pdf.page_of_paragraph(target.paragraph)
                && let Some(&top) = offsets.get(page_index)
            {
                let rect = egui::Rect::from_min_size(
                    egui::pos2(
                        ui.max_rect().left() + page_left,
                        origin + top + READING_PADDING + PAGE_PADDING_Y,
                    ),
                    egui::vec2(page_width, page_heights[page_index]),
                );
                ui.scroll_to_rect(rect, Some(egui::Align::Center));
            }
        });

        self.pdf_textures = textures;
        self.selection = selection;
        self.scroll_offset = output.state.unclamped_offset().y;

        if let Some(rect) = reveal_rect {
            centre_scroll(ui, rect);
            self.reveal = None;
        }

        if let Some((paragraph, word)) = click_action {
            self.play_from(paragraph, word);
        }
    }

    /// Moves the word cursor through the whole document. Crossing a paragraph
    /// boundary lands on the first or last word of the adjacent paragraph that
    /// has speech text. The true document edges stay put.
    fn step_word_across_paragraphs(&mut self, delta: isize) -> bool {
        let Some(document) = self.current.as_ref().and_then(|open| open.content.as_ref()) else {
            return false;
        };
        let counts = document
            .paragraphs()
            .iter()
            .map(|paragraph| word_ranges(paragraph).len())
            .collect::<Vec<_>>();
        let Some(paragraph) = self.reading.browse_cursor() else {
            return false;
        };
        let Some((paragraph, word)) =
            step_word(&counts, paragraph, self.reading.word_cursor(), delta)
        else {
            return false;
        };
        self.reading.set_cursor(paragraph, Some(word));
        true
    }

    fn handle_reading_input(
        &mut self,
        ui: &egui::Ui,
        paragraph_count: usize,
    ) -> Option<ScrollRequest> {
        if !self.document_input_active(ui.ctx()) {
            return None;
        }
        let input = ReadingInput::read(ui.ctx(), &self.keymap, true);
        if (input.first || input.last) && !self.pending_count.is_empty() {
            let digits = std::mem::take(&mut self.pending_count);
            match digits.parse::<usize>() {
                Ok(page) => self.jump_to_pdf_page(page),
                Err(_) => self.count_notice = Some("Invalid page number.".to_owned()),
            }
            return None;
        }
        if input.next
            || input.previous
            || input.previous_chapter
            || input.next_chapter
            || input.word_forward
            || input.word_back
            || input.word_end
            || input.first
            || input.last
            || input.line_start
            || input.line_end
        {
            self.follow_suspended = false;
            self.audio_follow = false;
            self.reveal = None;
            self.pdf_reveal_page = None;
            self.pdf_page_override = None;
        }
        let page_height = ui.available_height();
        if input.next {
            let before = self.reading.browse_cursor();
            self.reading.move_browse_cursor(1, paragraph_count);
            if self.reading.browse_cursor() != before {
                self.follow_direction = 1;
            }
        }
        if input.previous {
            let before = self.reading.browse_cursor();
            self.reading.move_browse_cursor(-1, paragraph_count);
            if self.reading.browse_cursor() != before {
                self.follow_direction = -1;
            }
        }
        if input.previous_chapter {
            self.move_to_adjacent_chapter(-1);
        }
        if input.next_chapter {
            self.move_to_adjacent_chapter(1);
        }

        if input.word_forward && self.step_word_across_paragraphs(1) {
            self.follow_direction = 1;
        }
        if input.word_back && self.step_word_across_paragraphs(-1) {
            self.follow_direction = -1;
        }
        if input.word_end && self.step_word_across_paragraphs(1) {
            self.follow_direction = 0;
        }
        if input.line_start {
            self.line_edge = Some(LineEdge::Start);
            self.follow_direction = 0;
        }
        if input.line_end {
            self.line_edge = Some(LineEdge::End);
            self.follow_direction = 0;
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
            self.reading.move_to_first(paragraph_count);
            return Some(ScrollRequest::Offset(0.0));
        }
        if input.last {
            self.reading.move_to_last(paragraph_count);
            return Some(ScrollRequest::Bottom);
        }

        if input.half_down || input.half_up {
            let delta = page_height * 0.5 * if input.half_down { 1.0 } else { -1.0 };
            return Some(ScrollRequest::Offset((self.scroll_offset + delta).max(0.0)));
        }

        None
    }
}

impl TransportInput {
    fn read(context: &egui::Context, keymap: &Keymap, enabled: bool) -> Self {
        let pressed = |action| enabled && keymap.action_pressed(context, action);

        Self {
            play_pause: pressed(Action::PlayPause),
            restart: pressed(Action::Restart),
            seek_back: pressed(Action::SeekBack),
            seek_forward: pressed(Action::SeekForward),
            clear_cursor: pressed(Action::ClearCursor),
            slower: pressed(Action::Slower),
            faster: pressed(Action::Faster),
        }
    }
}

impl ReadingInput {
    fn read(context: &egui::Context, keymap: &Keymap, enabled: bool) -> Self {
        let pressed = |action| enabled && keymap.action_pressed(context, action);

        Self {
            next: pressed(Action::NextParagraph),
            previous: pressed(Action::PreviousParagraph),
            previous_chapter: pressed(Action::PreviousChapter),
            next_chapter: pressed(Action::NextChapter),
            word_forward: pressed(Action::NextWord),
            word_back: pressed(Action::PreviousWord),
            word_end: pressed(Action::WordEnd),
            first: pressed(Action::FirstParagraph),
            last: pressed(Action::LastParagraph),
            half_down: pressed(Action::HalfPageDown),
            half_up: pressed(Action::HalfPageUp),
            line_start: pressed(Action::LineStart),
            line_end: pressed(Action::LineEnd),
            zoom_in: pressed(Action::ZoomIn),
            zoom_out: pressed(Action::ZoomOut),
            reset_zoom: pressed(Action::ResetZoom),
            zoom_delta: if enabled {
                context.input(|input| input.zoom_delta())
            } else {
                1.0
            },
        }
    }
}

fn sync_paragraph_heights(
    heights: &mut Vec<f32>,
    layout_font_size: &mut f32,
    layout_width: &mut f32,
    paragraphs: &[String],
    font_size: f32,
    width: f32,
    row_height: f32,
) {
    if heights.len() != paragraphs.len() || *layout_font_size <= 0.0 || *layout_width <= 0.0 {
        heights.clear();
        heights.resize(paragraphs.len(), 0.0);
        *layout_font_size = font_size;
        *layout_width = width;
    } else if *layout_font_size != font_size || *layout_width != width {
        let scale = (font_size / *layout_font_size) * (*layout_width / width);
        for height in heights.iter_mut().filter(|height| **height > 0.0) {
            *height *= scale;
        }
        *layout_font_size = font_size;
        *layout_width = width;
    }

    for (height, paragraph) in heights.iter_mut().zip(paragraphs) {
        if *height <= 0.0 {
            *height = estimated_paragraph_height(paragraph, font_size, width, row_height);
        }
    }
}

fn estimated_paragraph_height(text: &str, font_size: f32, width: f32, row_height: f32) -> f32 {
    let text_width = (width - PARAGRAPH_MARGIN * 2.0).max(1.0);
    let average_char_width = (font_size * 0.5).max(1.0);
    let chars_per_line = (text_width / average_char_width).max(1.0);
    let lines = (text.chars().count() as f32 / chars_per_line)
        .ceil()
        .max(1.0);
    lines * row_height + PARAGRAPH_MARGIN * 2.0
}

fn sync_epub_block_heights(
    heights: &mut Vec<f32>,
    layout_font_size: &mut f32,
    layout_width: &mut f32,
    blocks: &[EpubBlock],
    font_size: f32,
    width: f32,
    row_height: f32,
) {
    if heights.len() != blocks.len() || *layout_font_size <= 0.0 || *layout_width <= 0.0 {
        heights.clear();
        heights.resize(blocks.len(), 0.0);
        *layout_font_size = font_size;
        *layout_width = width;
    } else if *layout_font_size != font_size || *layout_width != width {
        let scale = (font_size / *layout_font_size) * (*layout_width / width);
        for height in heights.iter_mut().filter(|height| **height > 0.0) {
            *height *= scale;
        }
        *layout_font_size = font_size;
        *layout_width = width;
    }

    for (height, block) in heights.iter_mut().zip(blocks) {
        if *height <= 0.0 {
            *height = estimated_epub_block_height(block, font_size, width, row_height);
        }
    }
}

fn estimated_epub_block_height(
    block: &EpubBlock,
    font_size: f32,
    width: f32,
    row_height: f32,
) -> f32 {
    match block.kind {
        BlockKind::Image { .. } => EPUB_IMAGE_HEIGHT,
        BlockKind::Rule => EPUB_RULE_HEIGHT,
        _ => {
            let text = block.kind.display_text().unwrap_or_default();
            let size = epub_block_font_size(block, font_size);
            let (top, bottom, left, right) = epub_block_padding(block);
            let indent = epub_block_indent(block);
            let text_width = (width - left - right - indent).max(1.0);
            let line_height = (size * READER_LINE_HEIGHT).max(row_height);
            let chars_per_line = (text_width / (size * 0.5).max(1.0)).max(1.0);
            let wrapped = (text.chars().count() as f32 / chars_per_line)
                .ceil()
                .max(text.lines().count().max(1) as f32)
                .max(1.0);
            wrapped * line_height + top + bottom
        }
    }
}

fn epub_block_font_size(block: &EpubBlock, base: f32) -> f32 {
    match &block.kind {
        BlockKind::Heading { level, .. } => {
            base * match level {
                1 => 2.0,
                2 => 1.625,
                3 => 1.375,
                4 => 1.25,
                5 => 1.125,
                _ => 1.0,
            }
        }
        BlockKind::Code(_) => base * 0.92,
        _ => base,
    }
}

fn epub_block_padding(block: &EpubBlock) -> (f32, f32, f32, f32) {
    match &block.kind {
        BlockKind::Heading { .. } => (10.0, 4.0, 0.0, 0.0),
        BlockKind::Quote(_) => (6.0, 6.0, 14.0, 14.0),
        BlockKind::Code(_) => (10.0, 10.0, 10.0, 10.0),
        _ => (0.0, 0.0, 0.0, 0.0),
    }
}

fn epub_block_indent(block: &EpubBlock) -> f32 {
    match &block.kind {
        BlockKind::ListItem { depth, .. } => *depth as f32 * 20.0 + 20.0,
        _ => 0.0,
    }
}

struct PaintedEpubBlock {
    rect: egui::Rect,
    text: Option<(std::sync::Arc<egui::Galley>, egui::Pos2)>,
}

#[derive(Default)]
struct EpubHighlights {
    browse_word: Option<Range<usize>>,
    playback_paragraph: bool,
    playback_word: Option<Range<usize>>,
    selection: Option<Range<usize>>,
    search: Vec<Range<usize>>,
    active_search: Option<Range<usize>>,
    paragraph_color: egui::Color32,
    word_color: egui::Color32,
    cursor_color: egui::Color32,
}

/// Builds the laid-out text job for an EPUB block, shared by painting, line
/// edges, and follow targeting. Images and rules have no text job.
fn epub_block_job(
    ui: &egui::Ui,
    block: &EpubBlock,
    size: f32,
    text_width: f32,
    style: PageStyle,
) -> Option<egui::text::LayoutJob> {
    match &block.kind {
        BlockKind::Code(text) => Some(egui::text::LayoutJob::simple(
            text.clone(),
            egui::FontId::monospace(size),
            style.text,
            text_width,
        )),
        BlockKind::Quote(spans) => Some(epub_layout_job(
            ui, spans, size, text_width, true, style, false,
        )),
        BlockKind::Heading { spans, .. } => Some(epub_layout_job(
            ui, spans, size, text_width, false, style, true,
        )),
        BlockKind::Paragraph(spans) | BlockKind::ListItem { spans, .. } => Some(epub_layout_job(
            ui, spans, size, text_width, false, style, false,
        )),
        BlockKind::Image { .. } | BlockKind::Rule => None,
    }
}

fn paint_epub_block(
    ui: &mut egui::Ui,
    block: &EpubBlock,
    rect: egui::Rect,
    base_size: f32,
    selected: bool,
    style: PageStyle,
    highlights: EpubHighlights,
) -> PaintedEpubBlock {
    let text_color = style.text;
    let accent = highlights.cursor_color;

    match &block.kind {
        BlockKind::Image { alt, src } => {
            let rect =
                egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), EPUB_IMAGE_HEIGHT));
            ui.painter().rect_filled(rect, 4.0, style.code_bg);
            ui.painter().text(
                rect.left_top() + egui::vec2(12.0, 10.0),
                egui::Align2::LEFT_TOP,
                format!("[Image: {alt}]"),
                reader_font(base_size),
                text_color,
            );
            if !src.is_empty() {
                ui.painter().text(
                    rect.left_top() + egui::vec2(12.0, 10.0 + base_size * 1.4),
                    egui::Align2::LEFT_TOP,
                    src,
                    egui::FontId::monospace(base_size * 0.75),
                    style.weak,
                );
            }
            return PaintedEpubBlock { rect, text: None };
        }
        BlockKind::Rule => {
            let rect =
                egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), EPUB_RULE_HEIGHT));
            ui.painter().line_segment(
                [
                    egui::pos2(rect.left(), rect.center().y),
                    egui::pos2(rect.right(), rect.center().y),
                ],
                egui::Stroke::new(1.0, style.rule),
            );
            return PaintedEpubBlock { rect, text: None };
        }
        _ => {}
    }

    let size = epub_block_font_size(block, base_size);
    let (top, bottom, left, right) = epub_block_padding(block);
    let indent = epub_block_indent(block);
    let text_width = (rect.width() - left - right - indent).max(1.0);
    let Some(job) = epub_block_job(ui, block, size, text_width, style) else {
        return PaintedEpubBlock { rect, text: None };
    };
    let galley = ui.painter().layout_job(job);
    let height = (galley.size().y + top + bottom).max(size * 1.2);
    let rect = egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), height));
    let text_pos = egui::pos2(rect.left() + left + indent, rect.top() + top);

    if matches!(block.kind, BlockKind::Code(_)) {
        ui.painter().rect_filled(rect, 4.0, style.code_bg);
    } else if matches!(block.kind, BlockKind::Quote(_)) {
        ui.painter().rect_filled(rect, 4.0, style.quote_bg);
        ui.painter().line_segment(
            [
                egui::pos2(rect.left() + 3.0, rect.top() + 2.0),
                egui::pos2(rect.left() + 3.0, rect.bottom() - 2.0),
            ],
            egui::Stroke::new(2.0, style.rule),
        );
    }

    if highlights.playback_paragraph {
        let highlight_rect =
            egui::Rect::from_min_size(text_pos, egui::vec2(text_width, galley.size().y));
        ui.painter()
            .rect_filled(highlight_rect.expand(4.0), 4.0, highlights.paragraph_color);
    }

    if let Some(range) = highlights.playback_word {
        for word_rect in word_rects(&galley, text_pos, range) {
            ui.painter()
                .rect_filled(word_rect.expand(1.0), 2.0, highlights.word_color);
        }
    }

    if let Some(range) = highlights.selection {
        for rect in word_rects(&galley, text_pos, range) {
            ui.painter()
                .rect_filled(rect, 1.0, ui.visuals().selection.bg_fill);
        }
    }

    for range in &highlights.search {
        let active = highlights.active_search.as_ref() == Some(range);
        for rect in word_rects(&galley, text_pos, range.clone()) {
            ui.painter()
                .rect_filled(rect, 1.0, search_highlight(active));
        }
    }

    if let Some(range) = highlights.browse_word {
        for word_rect in word_rects(&galley, text_pos, range) {
            ui.painter().rect_stroke(
                word_rect.expand(2.0),
                0,
                egui::Stroke::new(1.5, accent),
                egui::StrokeKind::Inside,
            );
        }
    }

    ui.painter().galley(text_pos, galley.clone(), text_color);

    if let BlockKind::ListItem {
        ordered,
        number,
        depth,
        ..
    } = &block.kind
    {
        let marker = if *ordered {
            format!("{number}.")
        } else {
            "-".to_owned()
        };
        ui.painter().text(
            egui::pos2(rect.left() + *depth as f32 * 20.0, text_pos.y),
            egui::Align2::LEFT_TOP,
            marker,
            reader_font(base_size),
            text_color,
        );
    }

    if selected {
        ui.painter().rect_stroke(
            rect.expand(4.0),
            0,
            egui::Stroke::new(2.0, accent),
            egui::StrokeKind::Inside,
        );
    }

    PaintedEpubBlock {
        rect,
        text: Some((galley, text_pos)),
    }
}

fn epub_layout_job(
    _ui: &egui::Ui,
    spans: &[InlineSpan],
    size: f32,
    wrap_width: f32,
    force_italic: bool,
    style: PageStyle,
    force_bold: bool,
) -> egui::text::LayoutJob {
    let text_color = style.text;
    let link_color = egui::Color32::from_rgb(0x4f, 0x8f, 0xe8);
    let mut job = egui::text::LayoutJob::default();
    for span in spans {
        let bold = force_bold || span.style.bold;
        let font_id = if span.style.code {
            egui::FontId::monospace(size * 0.92)
        } else if bold {
            reader_bold_font(size)
        } else {
            reader_font(size)
        };
        let color = if span.style.link {
            link_color
        } else {
            text_color
        };
        let format = egui::TextFormat {
            font_id,
            color,
            italics: force_italic || span.style.italic,
            line_height: Some(size * READER_LINE_HEIGHT),
            underline: if span.style.link {
                egui::Stroke::new(1.0, link_color)
            } else {
                egui::Stroke::NONE
            },
            background: if span.style.code {
                style.code_bg
            } else {
                egui::Color32::TRANSPARENT
            },
            background_margin: if span.style.code {
                egui::Margin::symmetric(2, 0)
            } else {
                egui::Margin::ZERO
            },
            background_corner_radius: egui::CornerRadius::same(2),
            ..Default::default()
        };
        job.append(&span.text, 0.0, format);
    }
    job.wrap.max_width = wrap_width;
    job
}

fn line_edge_word(
    galley: &egui::Galley,
    words: &[Range<usize>],
    current: Option<usize>,
    edge: LineEdge,
) -> Option<usize> {
    let anchor = current
        .and_then(|index| words.get(index))
        .map_or(0, |range| range.start);
    let mut char_start = 0;
    let mut row = None;

    for placed in &galley.rows {
        let char_end = char_start + placed.glyphs.len();
        if anchor < char_end || (char_start == char_end && anchor == char_start) {
            row = Some(char_start..char_end);
            break;
        }
        char_start = char_end + usize::from(placed.ends_with_newline);
    }
    let row = row.or_else(|| {
        galley.rows.last().map(|last| {
            let start = galley
                .rows
                .iter()
                .map(|row| row.glyphs.len())
                .sum::<usize>();
            start..start + last.glyphs.len()
        })
    })?;

    let candidates = words
        .iter()
        .enumerate()
        .filter(|(_, range)| range.start < row.end && range.end > row.start)
        .map(|(index, _)| index);

    match edge {
        LineEdge::Start => candidates.min(),
        LineEdge::End => candidates.max(),
    }
}

/// Raw wheel input for the active reading view. A non-zero smooth delta comes
/// from the wheel or a trackpad swipe; Ctrl+wheel arrives as a zoom event and
/// does not suspend outline follow.
fn reading_wheel_scrolled(ui: &egui::Ui) -> bool {
    wheel_suspends_follow(ui.input(|input| input.smooth_scroll_delta.y))
}

fn wheel_suspends_follow(scroll_delta_y: f32) -> bool {
    scroll_delta_y.abs() > 0.0
}

fn spoken_word_index(text: &str, source: &Range<usize>) -> Option<usize> {
    if source.is_empty() {
        return None;
    }
    word_ranges(text)
        .iter()
        .position(|range| range.contains(&source.start))
}

/// The target that auto-follow tracks. While audio-follow is on, that is the
/// spoken word; otherwise it is the word under the browse cursor, falling back
/// to the paragraph.
fn active_reveal(
    highlight: Option<&PlaybackPosition>,
    browse_cursor: Option<usize>,
    word_cursor: Option<usize>,
    paragraphs: &[String],
    audio_follow: bool,
) -> Option<Reveal> {
    if audio_follow && let Some(position) = highlight.filter(|position| !position.source.is_empty())
    {
        return Some(Reveal {
            paragraph: position.paragraph,
            range: Some(position.source.clone()),
        });
    }
    let paragraph = browse_cursor?;
    let range = word_cursor
        .and_then(|word| paragraphs.get(paragraph).map(|text| (text, word)))
        .and_then(|(text, word)| word_ranges(text).get(word).cloned());
    Some(Reveal { paragraph, range })
}

/// Smallest rect covering a set of painted rows.
fn range_rect(rects: impl IntoIterator<Item = egui::Rect>) -> Option<egui::Rect> {
    rects.into_iter().reduce(egui::Rect::union)
}

/// Brings a target rect to the middle of the reading viewport. Shared by
/// search navigation, `Z`, and the follow fallback.
fn centre_scroll(ui: &egui::Ui, rect: egui::Rect) {
    ui.scroll_to_rect(rect, Some(egui::Align::Center));
}

fn follow_scroll(
    current: f32,
    viewport: f32,
    top: f32,
    bottom: f32,
    direction: i8,
    content_height: f32,
) -> Option<f32> {
    let visible_top = current;
    let visible_bottom = current + viewport;
    if top >= visible_top && bottom <= visible_bottom {
        return None;
    }

    let direction = match direction {
        0 => {
            if top < visible_top {
                -1
            } else {
                1
            }
        }
        ..0 => -1,
        _ => 1,
    };
    let margin = READING_PADDING;

    let target = if direction < 0 {
        let page = (current - viewport).max(0.0);
        if top < page || bottom > page + viewport - margin {
            (bottom - viewport + margin).max(0.0)
        } else {
            page
        }
    } else {
        let page = current + viewport;
        if top < page + margin || bottom > page + viewport {
            (top - margin).max(0.0)
        } else {
            page
        }
    };

    Some(target.clamp(0.0, (content_height - viewport).max(0.0)))
}

fn pdf_line_edge_word(
    pdf: &PdfReaderDocument,
    paragraph: usize,
    current: Option<usize>,
    edge: LineEdge,
) -> Option<usize> {
    let text = pdf.paragraphs().get(paragraph)?;
    let words = word_ranges(text);
    let sources = pdf.paragraph_sources(paragraph)?;
    let anchor_word = current
        .and_then(|index| words.get(index))
        .or_else(|| words.first())?;
    let anchor = word_source(sources, anchor_word)?;
    let page = pdf.pages().get(anchor.page_index)?;
    let line = page
        .paragraphs
        .iter()
        .flat_map(|paragraph| &paragraph.lines)
        .find(|line| {
            line.page_index == anchor.page_index && line_contains_y(line.bounds, &anchor)
        })?;

    let mut edge_word = None;
    for (index, range) in words.iter().enumerate() {
        let Some(source) = word_source(sources, range) else {
            continue;
        };
        if source.page_index == anchor.page_index && line_contains_y(line.bounds, &source) {
            edge_word = Some(index);
            if edge == LineEdge::Start {
                break;
            }
        }
    }
    edge_word
}

fn word_source(sources: &[Option<PdfCharSource>], range: &Range<usize>) -> Option<PdfCharSource> {
    range
        .clone()
        .find_map(|index| sources.get(index).copied().flatten())
}

fn line_contains_y(line: PdfBox, source: &PdfCharSource) -> bool {
    let y = (source.bounds.bottom + source.bounds.top) / 2.0;
    y >= line.bottom - 1.0 && y <= line.top + 1.0
}

fn word_at_position(
    painted: &PaintedEpubBlock,
    words: &[Range<usize>],
    position: egui::Pos2,
) -> Option<usize> {
    let (galley, text_pos) = painted.text.as_ref()?;
    word_at(galley, words, position, *text_pos)
}

fn burger_button(ui: &mut egui::Ui) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(30.0, 28.0), egui::Sense::click());
    let color = if response.hovered() {
        egui::Color32::WHITE
    } else {
        CHROME_TEXT
    };
    if response.hovered() {
        ui.painter()
            .rect_filled(rect, 4.0, egui::Color32::from_rgb(0x2a, 0x2a, 0x2a));
    }
    let left = rect.left() + 7.0;
    let right = rect.right() - 7.0;
    for step in 0..3 {
        let y = rect.center().y - 6.0 + step as f32 * 6.0;
        ui.painter().line_segment(
            [egui::pos2(left, y), egui::pos2(right, y)],
            egui::Stroke::new(1.6, color),
        );
    }
    response
}

struct TransportLayout {
    prev_center: egui::Pos2,
    play_center: egui::Pos2,
    next_center: egui::Pos2,
    time_pos: egui::Pos2,
    track_rect: egui::Rect,
    volume_rect: egui::Rect,
    volume_icon_center: egui::Pos2,
}

fn transport_icon_spacing(width: f32) -> f32 {
    if width < 720.0 {
        TRANSPORT_NARROW_ICON_SPACING
    } else {
        TRANSPORT_ICON_SPACING
    }
}

fn transport_volume_width(width: f32) -> f32 {
    (width * 0.16).clamp(TRANSPORT_NARROW_VOLUME_WIDTH, TRANSPORT_VOLUME_WIDTH)
}

fn transport_layout(rect: egui::Rect) -> TransportLayout {
    let center_x = rect.center().x;
    let icon_y = rect.top() + TRANSPORT_ICON_CENTER_Y;
    let spacing = transport_icon_spacing(rect.width());
    let volume_width = transport_volume_width(rect.width());
    let volume_rect = egui::Rect::from_min_size(
        egui::pos2(
            rect.right() - TRANSPORT_MARGIN - volume_width,
            icon_y - 10.0,
        ),
        egui::vec2(volume_width, 20.0),
    );
    let volume_icon_center = egui::pos2(volume_rect.left() - TRANSPORT_VOLUME_GAP, icon_y);
    let track_rect = egui::Rect::from_min_size(
        egui::pos2(
            rect.left() + TRANSPORT_MARGIN,
            rect.top() + TRANSPORT_TRACK_TOP,
        ),
        egui::vec2(
            rect.width() - 2.0 * TRANSPORT_MARGIN,
            TRANSPORT_TRACK_HEIGHT,
        ),
    );
    TransportLayout {
        prev_center: egui::pos2(center_x - spacing, icon_y),
        play_center: egui::pos2(center_x, icon_y),
        next_center: egui::pos2(center_x + spacing, icon_y),
        time_pos: egui::pos2(center_x, rect.top() + TRANSPORT_TIME_CENTER_Y),
        track_rect,
        volume_rect,
        volume_icon_center,
    }
}

#[derive(Clone, Copy)]
enum TransportIcon {
    Prev,
    Play,
    Pause,
    Next,
}

/// Joining the audio and worker threads can take long enough to show up as a
/// frame hitch, so the swap drops the old player off the UI thread.
fn discard_player(player: PlaybackPlayer) {
    let _ = std::thread::Builder::new()
        .name("ltmh-player-drop".to_owned())
        .spawn(move || drop(player));
}

/// Decides whether the ordinary-start spinner is visible. `None` drops the
/// timer. A start that already produced audio before the delay never shows a
/// spinner; one that showed keeps the minimum display time measured from when
/// it first became visible.
fn spin_should_show(
    shown: bool,
    generating: bool,
    requested: Duration,
    visible: Duration,
) -> Option<bool> {
    if shown {
        if !generating && visible >= START_SPINNER_MIN {
            None
        } else {
            Some(true)
        }
    } else if requested < START_SPINNER_DELAY {
        Some(false)
    } else if generating {
        Some(true)
    } else {
        None
    }
}

/// Dims the reading area and centres an indeterminate load indicator.
fn loading_overlay(ui: &mut egui::Ui, label: &str) {
    let rect = ui.max_rect();
    ui.interact(
        rect,
        ui.scope_id().with("loading_overlay"),
        egui::Sense::click_and_drag(),
    );
    ui.painter()
        .rect_filled(rect, 0.0, egui::Color32::from_black_alpha(170));
    let center = rect.center();
    let spinner =
        egui::Rect::from_center_size(center - egui::vec2(0.0, 14.0), egui::vec2(28.0, 28.0));
    egui::Spinner::new().size(28.0).paint_at(ui, spinner);
    ui.painter().text(
        center + egui::vec2(0.0, 28.0),
        egui::Align2::CENTER_CENTER,
        label,
        egui::FontId::proportional(14.0),
        CHROME_TEXT,
    );
}

/// Replaces the Play glyph while the player is being built off-thread.
fn transport_spinner(ui: &mut egui::Ui, center: egui::Pos2) {
    let rect = egui::Rect::from_center_size(center, egui::vec2(34.0, 32.0));
    ui.interact(
        rect,
        ui.scope_id().with(center.x.to_bits()).with("loading"),
        egui::Sense::hover(),
    );
    egui::Spinner::new()
        .size(20.0)
        .paint_at(ui, rect.shrink(6.0));
}

fn transport_icon(ui: &mut egui::Ui, center: egui::Pos2, icon: TransportIcon) -> egui::Response {
    let rect = egui::Rect::from_center_size(center, egui::vec2(34.0, 32.0));
    let response = ui.interact(
        rect,
        ui.scope_id().with(center.x.to_bits()),
        egui::Sense::click(),
    );
    let color = if response.hovered() {
        egui::Color32::WHITE
    } else {
        CHROME_TEXT
    };
    if response.hovered() {
        ui.painter()
            .rect_filled(rect, 16.0, egui::Color32::from_rgb(0x2a, 0x2a, 0x2a));
    }
    let painter = ui.painter();
    let c = rect.center();
    match icon {
        TransportIcon::Play => {
            painter.add(egui::Shape::convex_polygon(
                vec![
                    egui::pos2(c.x - 4.5, c.y - 7.5),
                    egui::pos2(c.x + 8.0, c.y),
                    egui::pos2(c.x - 4.5, c.y + 7.5),
                ],
                color,
                egui::Stroke::NONE,
            ));
        }
        TransportIcon::Pause => {
            painter.rect_filled(
                egui::Rect::from_min_size(egui::pos2(c.x - 5.0, c.y - 7.0), egui::vec2(3.5, 14.0)),
                1.0,
                color,
            );
            painter.rect_filled(
                egui::Rect::from_min_size(egui::pos2(c.x + 1.5, c.y - 7.0), egui::vec2(3.5, 14.0)),
                1.0,
                color,
            );
        }
        TransportIcon::Prev | TransportIcon::Next => {
            let direction = if matches!(icon, TransportIcon::Prev) {
                -1.0
            } else {
                1.0
            };
            let tip = egui::pos2(c.x + direction * 8.0, c.y);
            let back = egui::pos2(c.x - direction * 1.0, c.y - 7.0);
            let back_low = egui::pos2(c.x - direction * 1.0, c.y + 7.0);
            painter.add(egui::Shape::convex_polygon(
                vec![tip, back, back_low],
                color,
                egui::Stroke::NONE,
            ));
            let bar_x = c.x + direction * 6.5;
            painter.rect_filled(
                egui::Rect::from_min_size(
                    egui::pos2(bar_x - 1.25, c.y - 7.0),
                    egui::vec2(2.5, 14.0),
                ),
                0.5,
                color,
            );
        }
    }
    response
}

fn seek_track(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    fraction: f32,
    total_seconds: f64,
) -> Option<f32> {
    let response = ui.interact(
        rect,
        ui.scope_id().with("seek_track"),
        egui::Sense::click_and_drag(),
    );
    let painter = ui.painter();
    let y = rect.center().y;
    let track = egui::Rect::from_min_max(
        egui::pos2(rect.left(), y - 1.0),
        egui::pos2(rect.right(), y + 1.0),
    );
    painter.rect_filled(track, 1.0, egui::Color32::from_rgb(0x55, 0x55, 0x55));
    let x = rect.left() + fraction.clamp(0.0, 1.0) * rect.width();
    painter.rect_filled(
        egui::Rect::from_min_max(egui::pos2(rect.left(), y - 1.0), egui::pos2(x, y + 1.0)),
        1.0,
        egui::Color32::from_rgb(0x9a, 0x9a, 0x9a),
    );
    let thumb = egui::pos2(x, y);
    if response.hovered() || response.dragged() {
        painter.circle_filled(thumb, 5.0, egui::Color32::WHITE);
    } else {
        painter.circle_filled(thumb, 3.5, CHROME_TEXT);
    }
    let seek = if (response.clicked() || response.dragged())
        && let Some(position) = response.interact_pointer_pos()
    {
        Some(((position.x - rect.left()) / rect.width()).clamp(0.0, 1.0))
    } else {
        None
    };
    if let Some(position) = response.hover_pos() {
        let hover = ((position.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
        response.on_hover_text_at_pointer(format_duration(f64::from(hover) * total_seconds));
    }
    seek
}

/// Which popup a `PopupPlacement` tracks; one slot per window.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Popup {
    About,
    Licenses,
    Settings,
    Bookmarks,
    Relink,
}

impl Popup {
    fn slot(self) -> usize {
        self as usize
    }
}

#[derive(Clone, Copy, Default)]
struct PopupPlacement {
    /// A centre position still has to be applied on the current pass.
    pending: bool,
    /// The window has opened at least once this session. Reopens after this
    /// keep the dragged spot.
    shown: bool,
}

/// Transition state for every centred popup. egui may discard a pass and run
/// another within one frame, so a window that just opened asks for its centre
/// position on the first pass and again on the re-run pass.
#[derive(Clone, Default)]
struct PopupPlacements {
    slots: [PopupPlacement; 5],
}

impl PopupPlacements {
    fn slot(&mut self, popup: Popup) -> &mut PopupPlacement {
        &mut self.slots[popup.slot()]
    }
}

/// Decides whether a popup must be centred on this pass and returns the
/// placement state to store for the next one. `open_now` is the window's
/// visibility this pass; `pending` is the placement remembered from the
/// previous pass. `rerun` is true on the extra pass egui runs after a
/// `request_discard`.
///
/// The first pass on which the window opens sets `pending` and asks for a
/// discard. The re-run pass sees `rerun`, still centres, and clears `pending`
/// so later frames leave the window wherever the user put it.
fn popup_centre(state: PopupPlacement, open_now: bool, rerun: bool) -> (bool, PopupPlacement) {
    let first_open = open_now && !state.shown;
    let centre = open_now && (first_open || (state.pending && rerun));
    (
        centre,
        PopupPlacement {
            pending: open_now && first_open,
            shown: state.shown || open_now,
        },
    )
}

/// The shared outer size of every popup: 760×560, clamped to the content area
/// so small screens still fit.
const POPUP_SIZE: egui::Vec2 = egui::vec2(760.0, 560.0);

fn popup_size(ctx: &egui::Context) -> egui::Vec2 {
    let content = ctx.content_rect().size();
    egui::vec2(POPUP_SIZE.x.min(content.x), POPUP_SIZE.y.min(content.y))
}

/// Applies the shared popup size to a window builder.
fn sized_window<'a>(window: egui::Window<'a>, ctx: &egui::Context) -> egui::Window<'a> {
    window.resizable(false).fixed_size(popup_size(ctx))
}

/// Pins a popup body to the space the fixed window gives it, so short content
/// does not shrink the window below the shared size.
fn popup_body(ui: &mut egui::Ui) {
    let available = ui.available_size();
    ui.set_min_size(egui::vec2(available.x.max(1.0), available.y.max(1.0)));
}

/// Applies the first-open centre position to a window builder. The pivot is
/// always CENTER_CENTER so the position egui remembers for the session is the
/// window centre; only the first open sets an explicit position.
fn centred_window<'a>(
    window: egui::Window<'a>,
    centre: bool,
    ctx: &egui::Context,
) -> egui::Window<'a> {
    let window = sized_window(window, ctx).pivot(egui::Align2::CENTER_CENTER);
    if centre {
        window.current_pos(ctx.content_rect().center())
    } else {
        window
    }
}

/// Click result for the speaker: zero mutes, anything else restores the last
/// non-zero level.
fn toggle_volume(volume: f32, last_volume: f32) -> f32 {
    if volume > 0.0 {
        0.0
    } else {
        last_volume.clamp(0.0, 1.0).max(0.01)
    }
}

/// The clickable speaker: paints the tier icon and returns the click response.
/// Mute and unmute labels come from the icon itself, so no status strip is used.
fn speaker_icon(ui: &mut egui::Ui, center: egui::Pos2, volume: f32) -> egui::Response {
    let rect = egui::Rect::from_center_size(center, egui::vec2(22.0, 32.0));
    let response = ui.interact(
        rect,
        ui.scope_id().with("volume-icon"),
        egui::Sense::click(),
    );
    if response.hovered() {
        ui.painter()
            .rect_filled(rect, 6.0, egui::Color32::from_rgb(0x2a, 0x2a, 0x2a));
    }
    volume_icon(ui.painter(), center, volume);
    let action = if volume > 0.0 { "Mute" } else { "Unmute" };
    response.on_hover_text(format!("{action} ({:.0}%)", volume * 100.0))
}

fn volume_icon(painter: &egui::Painter, center: egui::Pos2, volume: f32) {
    let color = if volume > 0.0 {
        CHROME_TEXT
    } else {
        CHROME_WEAK
    };
    let body = egui::Rect::from_min_size(
        egui::pos2(center.x - 11.0, center.y - 3.0),
        egui::vec2(5.0, 6.0),
    );
    painter.rect_filled(body, 1.0, color);
    painter.add(egui::Shape::convex_polygon(
        vec![
            egui::pos2(center.x - 6.0, center.y - 3.0),
            egui::pos2(center.x - 1.0, center.y - 7.0),
            egui::pos2(center.x - 1.0, center.y + 7.0),
            egui::pos2(center.x - 6.0, center.y + 3.0),
        ],
        color,
        egui::Stroke::NONE,
    ));

    if volume <= 0.0 {
        let cross = egui::Stroke::new(1.6, color);
        painter.line_segment(
            [
                egui::pos2(center.x + 2.0, center.y - 4.0),
                egui::pos2(center.x + 8.0, center.y + 4.0),
            ],
            cross,
        );
        painter.line_segment(
            [
                egui::pos2(center.x + 8.0, center.y - 4.0),
                egui::pos2(center.x + 2.0, center.y + 4.0),
            ],
            cross,
        );
        return;
    }

    let stroke = egui::Stroke::new(1.2, color);
    let mut inner = Vec::new();
    for step in 0..=6 {
        let angle = -0.7 + step as f32 * 0.233;
        inner.push(egui::pos2(
            center.x + 1.0 + angle.cos() * 6.0,
            center.y + angle.sin() * 6.0,
        ));
    }
    painter.add(egui::Shape::line(inner, stroke));
    if volume >= 0.5 {
        let mut outer = Vec::new();
        for step in 0..=8 {
            let angle = -0.8 + step as f32 * 0.2;
            outer.push(egui::pos2(
                center.x + 1.0 + angle.cos() * 10.0,
                center.y + angle.sin() * 10.0,
            ));
        }
        painter.add(egui::Shape::line(outer, stroke));
    }
}

fn format_duration(seconds: f64) -> String {
    let seconds = seconds.max(0.0).round() as u64;
    let hours = seconds / 3600;
    let minutes = (seconds % 3600) / 60;
    let seconds = seconds % 60;
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

fn paragraph_offsets(heights: &[f32]) -> Vec<f32> {
    let mut offsets = Vec::with_capacity(heights.len());
    let mut top = 0.0;
    for height in heights {
        offsets.push(top);
        top += height + PARAGRAPH_GAP;
    }
    offsets
}

fn page_offsets(heights: &[f32]) -> Vec<f32> {
    let mut offsets = Vec::with_capacity(heights.len());
    let mut top = 0.0;
    for height in heights {
        offsets.push(top);
        top += height + PDF_PAGE_GAP;
    }
    offsets
}

fn pdf_page_heights(pages: &[ReaderPage], page_width: f32) -> Vec<f32> {
    pages
        .iter()
        .map(|page| {
            if page.width > 0.0 {
                page_width * page.height / page.width
            } else {
                page_width
            }
        })
        .collect()
}

fn pdf_rect(page: &ReaderPage, page_rect: egui::Rect, scale: f32, bounds: PdfBox) -> egui::Rect {
    egui::Rect::from_min_max(
        egui::pos2(
            page_rect.left() + bounds.left * scale,
            page_rect.top() + (page.height - bounds.top) * scale,
        ),
        egui::pos2(
            page_rect.left() + bounds.right * scale,
            page_rect.top() + (page.height - bounds.bottom) * scale,
        ),
    )
}

fn paint_paragraph_highlight(
    painter: &egui::Painter,
    page: &ReaderPage,
    page_rect: egui::Rect,
    scale: f32,
    lines: &[crate::pdf_layout::PdfLine],
    color: egui::Color32,
) {
    for line in lines {
        let band = pdf_rect(page, page_rect, scale, line.bounds);
        painter.rect_filled(band.expand2(egui::vec2(2.0, 1.0)), 3.0, color);
    }
}

fn paint_word_highlight(
    painter: &egui::Painter,
    page: &ReaderPage,
    page_rect: egui::Rect,
    scale: f32,
    sources: Option<&[Option<PdfCharSource>]>,
    range: Range<usize>,
    color: egui::Color32,
) {
    paint_char_range(painter, page, page_rect, scale, sources, range, color);
}

fn paint_char_range(
    painter: &egui::Painter,
    page: &ReaderPage,
    page_rect: egui::Rect,
    scale: f32,
    sources: Option<&[Option<PdfCharSource>]>,
    range: Range<usize>,
    color: egui::Color32,
) {
    let Some(sources) = sources.and_then(|sources| sources.get(range)) else {
        return;
    };

    // Union the character boxes per visual line so a word paints as one
    // rounded band instead of a string of per-glyph fragments. A word that
    // wraps or a multi-line selection produces one band per line run.
    let boxes = sources
        .iter()
        .flatten()
        .filter(|source| source.page_index == page.index)
        .map(|source| source.bounds);

    for band in char_range_bands(boxes) {
        painter.rect_filled(
            pdf_rect(page, page_rect, scale, band).expand(1.0),
            3.0,
            color,
        );
    }
}

/// Merges per-character boxes into one band per visual line.
fn char_range_bands(bounds: impl IntoIterator<Item = PdfBox>) -> Vec<PdfBox> {
    let mut bands: Vec<PdfBox> = Vec::new();
    for bounds in bounds {
        let merged = bands.last_mut().is_some_and(|band| {
            let vertical_overlap = bounds.bottom < band.top && bounds.top > band.bottom;
            let gap = (bounds.left - band.right).max(band.left - bounds.right);
            vertical_overlap && gap <= bounds.height().max(1.0) * 2.0
        });
        if merged {
            let band = bands.last_mut().expect("checked above");
            band.left = band.left.min(bounds.left);
            band.right = band.right.max(bounds.right);
            band.bottom = band.bottom.min(bounds.bottom);
            band.top = band.top.max(bounds.top);
        } else {
            bands.push(bounds);
        }
    }
    bands
}

/// Screen rect covering a character range's PDF source boxes, unioned across
/// the visual lines the range touches.
fn pdf_char_band(
    page: &ReaderPage,
    page_rect: egui::Rect,
    scale: f32,
    sources: Option<&[Option<PdfCharSource>]>,
    range: Range<usize>,
) -> Option<egui::Rect> {
    let sources = sources?.get(range)?;
    range_rect(
        char_range_bands(
            sources
                .iter()
                .flatten()
                .filter(|source| source.page_index == page.index)
                .map(|source| source.bounds),
        )
        .into_iter()
        .map(|band| pdf_rect(page, page_rect, scale, band)),
    )
}

/// Screen rect covering every reconstructed line of one paragraph.
fn pdf_lines_band(
    page: &ReaderPage,
    page_rect: egui::Rect,
    scale: f32,
    lines: &[crate::pdf_layout::PdfLine],
) -> Option<egui::Rect> {
    range_rect(
        lines
            .iter()
            .map(|line| pdf_rect(page, page_rect, scale, line.bounds)),
    )
}

fn paint_paragraph_cursor(
    painter: &egui::Painter,
    page: &ReaderPage,
    page_rect: egui::Rect,
    scale: f32,
    lines: &[crate::pdf_layout::PdfLine],
    accent: egui::Color32,
) {
    for line in lines {
        painter.rect_stroke(
            pdf_rect(page, page_rect, scale, line.bounds).expand(2.0),
            1.0,
            egui::Stroke::new(1.5, accent),
            egui::StrokeKind::Inside,
        );
    }
}

fn pdf_click_target(
    pdf: &PdfReaderDocument,
    page: &ReaderPage,
    page_rect: egui::Rect,
    scale: f32,
    position: egui::Pos2,
) -> Option<(usize, Option<usize>)> {
    if scale <= 0.0 {
        return None;
    }

    let x = (position.x - page_rect.left()) / scale;
    let y = page.height - (position.y - page_rect.top()) / scale;
    pdf.target_at(page.index, x, y)
}

fn pdf_char_target(
    pdf: &PdfReaderDocument,
    page: &ReaderPage,
    page_rect: egui::Rect,
    scale: f32,
    position: egui::Pos2,
) -> Option<(usize, usize)> {
    if scale <= 0.0 {
        return None;
    }

    let x = (position.x - page_rect.left()) / scale;
    let y = page.height - (position.y - page_rect.top()) / scale;
    pdf.char_at(page.index, x, y)
}

/// Drops keyboard focus so a closed Settings field cannot swallow `Ctrl+C`.
fn surrender_text_focus(ui: &mut egui::Ui) {
    if let Some(id) = ui.memory(|memory| memory.focused()) {
        ui.memory_mut(|memory| memory.surrender_focus(id));
    }
}

fn char_at(galley: &egui::Galley, position: egui::Pos2, origin: egui::Pos2) -> usize {
    galley.cursor_from_pos(position - origin).index.0
}

fn search_highlight(active: bool) -> egui::Color32 {
    if active {
        egui::Color32::from_rgba_unmultiplied(255, 190, 30, 150)
    } else {
        egui::Color32::from_rgba_unmultiplied(255, 220, 80, 80)
    }
}

fn snippet(text: &str) -> String {
    const LIMIT: usize = 90;
    let mut snippet = text.chars().take(LIMIT).collect::<String>();
    if text.chars().count() > LIMIT {
        snippet.push('…');
    }
    snippet
}

fn search_strip_rect(screen: egui::Rect) -> egui::Rect {
    let width = SEARCH_STRIP_WIDTH.min((screen.width() - 2.0 * SEARCH_STRIP_MARGIN).max(280.0));
    let bottom = screen.bottom() - TRANSPORT_HEIGHT - SEARCH_STRIP_GAP;
    let top = (bottom - SEARCH_STRIP_HEIGHT).max(screen.top());
    egui::Rect::from_min_size(
        egui::pos2(screen.left() + SEARCH_STRIP_MARGIN, top),
        egui::vec2(width, bottom - top),
    )
}

fn first_visible_paragraph(offsets: &[f32], heights: &[f32], view_min: f32) -> usize {
    let first = offsets.partition_point(|&top| top < view_min);
    first.saturating_sub(1).min(heights.len())
}

fn last_visible_paragraph(offsets: &[f32], view_max: f32, count: usize) -> usize {
    (offsets.partition_point(|&top| top <= view_max) + 1).min(count)
}

/// Index of the word whose painted rect contains `position`, or None for
/// whitespace and padding. Uses the same per-row rects as the highlights so a
/// click on the right half of the last glyph still selects that word.
fn word_at(
    galley: &egui::Galley,
    words: &[Range<usize>],
    position: egui::Pos2,
    origin: egui::Pos2,
) -> Option<usize> {
    words.iter().position(|range| {
        word_rects(galley, origin, range.clone())
            .iter()
            .any(|rect| rect.expand(0.5).contains(position))
    })
}

/// One rect per row the character range covers, so a word that reaches a line
/// wrap does not highlight the end of the previous row and the start of the
/// next as one block.
fn word_rects(galley: &egui::Galley, origin: egui::Pos2, range: Range<usize>) -> Vec<egui::Rect> {
    let mut rects = Vec::new();
    let mut character = 0;

    for row in &galley.rows {
        let mut left = f32::INFINITY;
        let mut right = f32::NEG_INFINITY;

        for glyph in &row.row.glyphs {
            if range.contains(&character) {
                let x = row.pos.x + glyph.pos.x;
                left = left.min(x);
                right = right.max(x + glyph.advance_width);
            }
            character += 1;
        }

        if left <= right {
            rects.push(egui::Rect::from_min_max(
                egui::pos2(origin.x + left, origin.y + row.pos.y),
                egui::pos2(origin.x + right, origin.y + row.pos.y + row.row.size.y),
            ));
        }
    }

    rects
}

fn stepped_speed(current: u16, delta: i16) -> u16 {
    (i32::from(current) + i32::from(delta))
        .clamp(i32::from(SPEED_MIN_PERCENT), i32::from(SPEED_MAX_PERCENT)) as u16
}

/// The value to commit when Apply is pressed, `None` when the draft already
/// matches the applied speed.
fn pending_speed(draft: u16, applied: u16) -> Option<u16> {
    (draft != applied).then_some(draft)
}

fn pronunciation_reload_ready(
    draft: &str,
    applied_digest: Option<&str>,
    saved_digest: &str,
) -> bool {
    let Ok((map, _)) = PronunciationMap::parse(draft) else {
        return false;
    };
    let digest = map.digest();
    match applied_digest {
        Some(applied) => digest != applied,
        None => digest != saved_digest,
    }
}

fn join_parse_errors(errors: &[ParseError]) -> String {
    errors
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("\n")
}

/// Rounds a percentage of the usable thread pool, never below one thread.
fn thread_preset_count(default_threads: usize, percent: usize) -> usize {
    ((default_threads * percent + 50) / 100).max(1)
}

fn adjacent_paragraph(current: usize, delta: isize, count: usize) -> Option<usize> {
    if count == 0 {
        return None;
    }

    let current = current.min(count - 1);
    let next = if delta < 0 {
        current.checked_sub(delta.unsigned_abs())?
    } else {
        current.checked_add(delta as usize)?
    };
    (next < count).then_some(next)
}

/// Steps one word through the whole paragraph stream. `None` starts at the
/// first or last word of the current paragraph. Empty paragraphs are skipped
/// when the cursor crosses a boundary.
fn step_word(
    word_counts: &[usize],
    paragraph: usize,
    word: Option<usize>,
    delta: isize,
) -> Option<(usize, usize)> {
    if delta == 0 || word_counts.is_empty() {
        return None;
    }
    let mut paragraph = paragraph.min(word_counts.len() - 1);
    let mut word = word;

    loop {
        let count = word_counts[paragraph];
        if count > 0 {
            match word {
                None => return Some((paragraph, if delta < 0 { count - 1 } else { 0 })),
                Some(index) if delta > 0 && index + 1 < count => {
                    return Some((paragraph, index + 1));
                }
                Some(index) if delta < 0 && index > 0 => {
                    return Some((paragraph, index - 1));
                }
                _ => {}
            }
        }

        paragraph = if delta < 0 {
            paragraph.checked_sub(1)?
        } else {
            paragraph + 1
        };
        if paragraph >= word_counts.len() {
            return None;
        }
        word = None;
    }
}

fn voice_label(voice: &str) -> &str {
    if voice == DEFAULT_VOICE_BLEND {
        "Default"
    } else {
        voice
    }
}

fn playback_schedule(document: &dyn Document) -> Vec<PlaybackBlock> {
    let mut schedule = Vec::new();

    for (paragraph, text) in document.paragraphs().iter().enumerate() {
        for block in tts::segment(text) {
            schedule.push(PlaybackBlock::new(paragraph, block));
        }
    }

    schedule
}

fn chapter_positions(chapters: &[Chapter]) -> Vec<ChapterPosition> {
    let mut positions = chapters
        .iter()
        .map(|chapter| chapter_position(chapter.target))
        .collect::<Vec<_>>();
    positions.sort_unstable();
    positions.dedup();
    positions
}

/// Marks the chapter whose target is the last one at or before the cursor.
fn chapter_is_current(
    chapters: &[Chapter],
    index: usize,
    current: Option<ChapterPosition>,
) -> bool {
    let Some(current) = current else {
        return false;
    };
    let Some(chapter) = chapters.get(index) else {
        return false;
    };
    let start = chapter_position(chapter.target);
    let next = chapters
        .get(index + 1)
        .map(|next| chapter_position(next.target));
    start <= current && next.is_none_or(|next| current < next)
}

/// The chapter row that `current` belongs to, if any.
fn current_chapter_index(chapters: &[Chapter], current: Option<ChapterPosition>) -> Option<usize> {
    let current = current?;
    chapters
        .iter()
        .enumerate()
        .find_map(|(index, _)| chapter_is_current(chapters, index, Some(current)).then_some(index))
}

fn chapter_position(target: ChapterTarget) -> ChapterPosition {
    match target {
        ChapterTarget::Paragraph(paragraph) => ChapterPosition::Paragraph(paragraph),
        ChapterTarget::PdfPage(page) => ChapterPosition::PdfPage(page),
    }
}

fn adjacent_chapter(
    targets: &[ChapterPosition],
    current: Option<ChapterPosition>,
    delta: isize,
) -> Option<ChapterPosition> {
    let first = targets.first()?;

    match (delta, current) {
        (..0, Some(current)) => targets
            .iter()
            .rev()
            .find(|target| **target < current)
            .copied()
            .or_else(|| (current < *first).then_some(*first)),
        (..0, None) | (0.., None) => Some(*first),
        (0.., Some(current)) => targets
            .iter()
            .find(|target| **target > current)
            .copied()
            .or_else(|| (current < *first).then_some(*first)),
    }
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

impl ReaderApp {
    fn sync_window_title(&mut self, ctx: &egui::Context) {
        let title = self
            .current
            .as_ref()
            .map(|open| open.record.title.clone())
            .unwrap_or_else(|| "listentomyhomework".to_owned());
        if self.window_title.as_deref() != Some(title.as_str()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.window_title = Some(title);
        }
    }

    fn menu_items(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if ui.button("Open").clicked() {
            self.open_dialog();
            ui.close();
        }
        ui.menu_button("Recents", |ui| {
            if self.recents.is_empty() {
                ui.label("No recent documents.");
            }
            for document in self.recents.clone() {
                let missing = !Path::new(&document.path).exists();
                let label = if missing {
                    format!("{} — {} (missing)", document.title, document.path)
                } else {
                    format!("{} — {}", document.title, document.path)
                };
                if ui.button(label).clicked() {
                    self.open_recent(document);
                    ui.close();
                }
            }
        });
        ui.separator();
        ui.menu_button("Reading", |ui| {
            let has_chapters = !self.chapters().is_empty();
            if ui
                .add_enabled(has_chapters, egui::Button::new("Previous chapter"))
                .clicked()
            {
                self.move_to_adjacent_chapter(-1);
                ui.close();
            }
            if ui
                .add_enabled(has_chapters, egui::Button::new("Next chapter"))
                .clicked()
            {
                self.move_to_adjacent_chapter(1);
                ui.close();
            }
            if ui.button("Contents").clicked() {
                self.open_contents();
                ui.close();
            }
            if ui.button("Search").clicked() {
                self.open_search();
                ui.close();
            }
            if ui.button("Bookmarks").clicked() {
                self.show_bookmarks = true;
                self.show_chapters = false;
                ui.close();
            }
        });
        if ui.button("Settings").clicked() {
            self.open_settings(SettingsTab::Model);
            ui.close();
        }
        if ui.button("About").clicked() {
            self.show_about = true;
            self.show_chapters = false;
            ui.close();
        }
        if ui.button("Exit").clicked() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    fn pdf_page_counter(&self) -> Option<(usize, usize)> {
        let pdf = self
            .current
            .as_ref()
            .and_then(|open| open.content.as_ref())
            .and_then(|document| document.pdf_view())?;
        let total = pdf.pages().len();
        if total == 0 {
            return None;
        }
        let page = self
            .pdf_page_override
            .filter(|&page| page < total)
            .or_else(|| {
                self.reading
                    .browse_cursor()
                    .and_then(|paragraph| pdf.page_of_paragraph(paragraph))
            })
            .unwrap_or(0);
        Some((page + 1, total))
    }

    fn playback_times(&self) -> (f64, f64) {
        if let Some(player) = self.player.as_ref() {
            return player.timing();
        }
        let chars = self
            .current
            .as_ref()
            .and_then(|open| open.content.as_ref())
            .map_or(0, |document| {
                document
                    .paragraphs()
                    .iter()
                    .map(|paragraph| paragraph.chars().count())
                    .sum()
            });
        let rate = SPEECH_CHARS_PER_SECOND * f64::from(self.speed_percent) / 100.0;
        (0.0, chars as f64 / rate.max(1.0))
    }

    fn transport_bar(&mut self, ui: &mut egui::Ui) {
        let rect = ui.max_rect();
        let layout = transport_layout(rect);
        let painter = ui.painter().clone();

        if let Some((page, total)) = self.pdf_page_counter() {
            painter.text(
                egui::pos2(rect.left() + 24.0, layout.play_center.y),
                egui::Align2::LEFT_CENTER,
                format!("{page} / {total}"),
                egui::FontId::monospace(13.0),
                CHROME_TEXT,
            );
        }

        let playing = self.player.as_ref().is_some_and(PlaybackPlayer::is_playing);
        let generating = self.player.as_ref().is_some_and(PlaybackPlayer::is_busy);
        let cold_loading = self.player_load_pending();
        let loading = self.start_spinner_visible();
        let interactive = !self.file_load_active();
        if transport_icon(ui, layout.prev_center, TransportIcon::Prev).clicked() && interactive {
            self.move_playback_to_adjacent_paragraph(-1);
        }
        if loading {
            transport_spinner(ui, layout.play_center);
        } else if transport_icon(
            ui,
            layout.play_center,
            if playing {
                TransportIcon::Pause
            } else {
                TransportIcon::Play
            },
        )
        .clicked()
            && interactive
        {
            self.toggle_playback();
        }
        if transport_icon(ui, layout.next_center, TransportIcon::Next).clicked() && interactive {
            self.move_playback_to_adjacent_paragraph(1);
        }

        let (elapsed, total) = self.playback_times();
        if cold_loading {
            painter.text(
                layout.time_pos,
                egui::Align2::CENTER_CENTER,
                "Loading voice…",
                egui::FontId::monospace(12.0),
                CHROME_TEXT,
            );
        } else {
            let time = format!("{} / {}", format_duration(elapsed), format_duration(total));
            painter.text(
                layout.time_pos,
                egui::Align2::CENTER_CENTER,
                &time,
                egui::FontId::monospace(12.0),
                if generating { CHROME_TEXT } else { CHROME_WEAK },
            );
        }

        let fraction = if total > 0.0 {
            (elapsed / total).clamp(0.0, 1.0)
        } else {
            0.0
        };
        if interactive
            && let Some(fraction) = seek_track(ui, layout.track_rect, fraction as f32, total)
            && let Some(player) = self.player.as_mut()
        {
            player.seek_fraction(fraction as f64);
        }

        let mut volume_changed = false;
        let mut volume_saved = false;
        ui.scope_builder(egui::UiBuilder::new().max_rect(layout.volume_rect), |ui| {
            ui.spacing_mut().slider_width = (layout.volume_rect.width() - 52.0).clamp(44.0, 108.0);
            let response = ui
                .add_enabled_ui(interactive, |ui| {
                    ui.add_sized(
                        layout.volume_rect.size(),
                        egui::Slider::new(&mut self.volume, 0.0..=1.0)
                            .show_value(false)
                            .custom_formatter(|value, _| format!("{:.0}%", value * 100.0)),
                    )
                })
                .inner;
            volume_saved = (response.changed() && !response.dragged()) || response.drag_stopped();
            volume_changed = response.changed();
        });
        let icon = speaker_icon(ui, layout.volume_icon_center, self.volume);
        if icon.clicked() && interactive {
            self.volume = toggle_volume(self.volume, self.last_volume);
            volume_changed = true;
            volume_saved = true;
        }
        if volume_changed {
            self.apply_volume();
        }
        if volume_saved {
            self.save_preferences();
        }
    }

    /// Pushes the slider value to the running output and remembers the last
    /// non-zero level for the mute toggle.
    fn apply_volume(&mut self) {
        if self.volume > 0.0 {
            self.last_volume = self.volume;
        }
        if let Some(player) = self.player.as_mut() {
            player.set_volume(self.volume);
        }
    }
}

impl eframe::App for ReaderApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let frame_started = Instant::now();
        let ctx = ui.ctx().clone();
        self.sync_window_title(&ctx);

        self.keys_blocked = false;
        let was_capturing = self.capturing.is_some();
        if let Some(action) = self.capturing {
            match capture_binding(&ctx) {
                Capture::Binding(binding) => self.apply_captured_binding(action, binding),
                Capture::Cancelled => {
                    self.capturing = None;
                    self.keybind_error = None;
                }
                Capture::Pending => {}
            }
        }
        if was_capturing {
            self.keys_blocked = true;
        }
        if self.search.is_open() {
            self.keys_blocked = true;
            self.pending_count.clear();
        }

        let perf_action = self.perf.as_mut().map(PerfRun::begin_frame);
        match perf_action {
            Some(PerfAction::Scroll) => {
                self.perf_scroll = Some(self.scroll_offset + PERF_SCROLL_STEP);
            }
            Some(PerfAction::Zoom(zoom_in)) => {
                if zoom_in {
                    self.reading.zoom_in();
                } else {
                    self.reading.zoom_out();
                }
            }
            Some(PerfAction::LoadModel) => {
                self.start_playback();
                let pending = self.player_load_pending();
                let ready = self.player.is_some();
                if (ready || !pending)
                    && let Some(perf) = self.perf.as_mut()
                {
                    perf.model_ready(ready);
                }
            }
            Some(PerfAction::None) | None => {}
        }
        if self.perf.is_some() {
            ctx.request_repaint();
        }

        self.poll_background_loads(&ctx);
        if self.handle_count_keys(&ctx) {
            self.keys_blocked = true;
        }

        let poll = self.player.as_mut().map(PlaybackPlayer::poll);
        match poll {
            Some(Ok(true)) => ctx.request_repaint_after(PLAYBACK_REPAINT),
            Some(Err(error)) => self.error = Some(error.to_string()),
            _ => {}
        }

        let input_enabled = self.reader_keys_active(&ctx);
        let document_input = self.document_input_active(&ctx);
        let transport = TransportInput::read(&ctx, &self.keymap, document_input);
        if transport.clear_cursor {
            if self.show_chapters {
                self.show_chapters = false;
            } else if self.search.is_open() {
                self.search.close();
            } else {
                self.reading.clear_cursor();
                self.audio_follow = false;
                self.pdf_reveal_page = None;
                self.pdf_page_override = None;
            }
            self.selection = None;
        }
        if transport.seek_back
            && let Some(player) = self.player.as_mut()
        {
            player.seek_by(-SEEK_SECONDS);
        }
        if transport.seek_forward
            && let Some(player) = self.player.as_mut()
        {
            player.seek_by(SEEK_SECONDS);
        }
        if transport.slower {
            self.change_speed(-SPEED_STEP_PERCENT);
        }
        if transport.faster {
            self.change_speed(SPEED_STEP_PERCENT);
        }
        if transport.restart {
            self.start_playback();
        }
        if transport.play_pause {
            self.toggle_playback();
        }

        if input_enabled {
            if self.keymap.action_pressed(&ctx, Action::Quit) {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            if self.keymap.action_pressed(&ctx, Action::Open) {
                self.open_dialog();
            }
            if self.keymap.action_pressed(&ctx, Action::Help) {
                if self.show_settings && self.settings_tab == SettingsTab::Help {
                    self.show_settings = false;
                    self.settings_speed_percent = None;
                    self.settings_pronunciation = None;
                    self.capturing = None;
                    self.keybind_error = None;
                } else {
                    self.open_settings(SettingsTab::Help);
                }
            }
            if self.keymap.action_pressed(&ctx, Action::Fullscreen) {
                self.fullscreen = !self.fullscreen;
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.fullscreen));
            }
            if self.keymap.action_pressed(&ctx, Action::Theme) {
                self.reading.toggle_theme();
                // Page textures are baked for one theme; re-render the visible
                // pages on the next frame.
                self.pdf_textures.clear();
            }
            if document_input && self.keymap.action_pressed(&ctx, Action::Search) {
                if self.search.is_open() {
                    self.search.close();
                } else {
                    self.open_search();
                }
            }
            if document_input && self.keymap.action_pressed(&ctx, Action::ToggleContents) {
                if self.show_chapters {
                    self.show_chapters = false;
                } else {
                    self.open_contents();
                }
            }
            if document_input && self.keymap.action_pressed(&ctx, Action::ToggleBookmark) {
                self.toggle_bookmark();
            }
            if self.copy_shortcut_pressed(&ctx) {
                let copied = self.selection_text().filter(|text| !text.is_empty());
                if let Some(text) = copied {
                    ctx.copy_text(text);
                    self.notice = Some("Copied selection.".to_owned());
                }
            }
        }

        // Match navigation stays available while the Search window is open,
        // unless its query field owns the keyboard.
        if self.capturing.is_none() && !self.text_input_focused(&ctx) && !self.file_load_active() {
            if self.keymap.action_pressed(&ctx, Action::NextMatch) {
                self.search.next();
                if let Some(index) = self.search.active_index() {
                    self.jump_to_search_match(index);
                }
            }
            if self.keymap.action_pressed(&ctx, Action::PreviousMatch) {
                self.search.previous();
                if let Some(index) = self.search.active_index() {
                    self.jump_to_search_match(index);
                }
            }
        }

        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = CHROME;
        visuals.window_fill = CHROME;
        visuals.extreme_bg_color = SURROUND;
        visuals.override_text_color = Some(CHROME_TEXT);
        ctx.set_visuals(visuals);

        egui::Panel::top("top_bar")
            .exact_size(TOP_BAR_HEIGHT)
            .frame(
                egui::Frame::NONE
                    .fill(CHROME)
                    .inner_margin(egui::Margin::symmetric(12, 5)),
            )
            .show(ui, |ui| {
                let response = burger_button(ui);
                egui::Popup::menu(&response)
                    .close_behavior(egui::PopupCloseBehavior::CloseOnClick)
                    .show(|ui| {
                        self.menu_items(ui, &ctx);
                    });
            });

        egui::Panel::bottom("transport_bar")
            .exact_size(TRANSPORT_HEIGHT)
            .frame(egui::Frame::NONE.fill(CHROME))
            .show(ui, |ui| {
                self.transport_bar(ui);
            });

        let overlay_label = self.loading_overlay_label();
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(SURROUND))
            .show(ui, |ui| {
                if let Some(error) = &self.error {
                    ui.colored_label(egui::Color32::from_rgb(0xff, 0x76, 0x76), error);
                }
                if let Some(notice) = &self.notice {
                    ui.colored_label(egui::Color32::from_rgb(0x8f, 0xd6, 0x8f), notice);
                }

                if self
                    .current
                    .as_ref()
                    .is_some_and(|open| open.content.is_some())
                {
                    self.reading_view(ui);
                } else if let Some(open) = &self.current {
                    ui.vertical_centered(|ui| {
                        ui.add_space(80.0);
                        ui.heading(&open.record.title);
                        ui.label(&open.record.path);
                    });
                } else if self.recents.is_empty() {
                    ui.centered_and_justified(|ui| {
                        ui.vertical_centered(|ui| {
                            ui.label("Open a document to begin.");
                            if ui.button("Open document…").clicked() {
                                self.open_dialog();
                            }
                        });
                    });
                } else {
                    ui.vertical_centered(|ui| {
                        ui.add_space(60.0);
                        ui.heading("Recents");
                    });
                    ui.add_space(12.0);
                    ui.vertical_centered(|ui| {
                        for document in self.recents.clone() {
                            let missing = !Path::new(&document.path).exists();
                            let label = if missing {
                                format!("{} — {} (missing)", document.title, document.path)
                            } else {
                                format!("{} — {}", document.title, document.path)
                            };
                            if ui.button(label).clicked() {
                                self.open_recent(document);
                            }
                        }
                    });
                }

                if let Some(label) = overlay_label {
                    loading_overlay(ui, label);
                }
            });

        if self.show_about {
            self.about_window(&ctx);
        }

        if self.show_licenses {
            self.license_window(&ctx);
        }

        if self.show_chapters {
            self.chapter_sidebar(&ctx);
        }
        if self.show_settings {
            self.settings_window(&ctx);
        }
        if self.search.is_open() {
            self.search_strip(&ctx);
        }
        if !self.pending_count.is_empty() || self.count_notice.is_some() {
            self.count_strip(&ctx);
        }
        if self.show_bookmarks {
            self.bookmark_overlay(&ctx);
        }
        if self.relink.is_some() {
            self.relink_window(&ctx);
        }

        if self.player.as_ref().is_some_and(PlaybackPlayer::is_busy) {
            ctx.request_repaint_after(PLAYBACK_REPAINT);
        }

        self.finish_startup_trace(&ctx);
        self.text_focus_last_frame = ctx.text_edit_focused();

        if let Some(perf) = self.perf.as_mut()
            && perf.end_frame(frame_started.elapsed())
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

impl ReaderApp {
    /// Prints the main-entry-to-first-frame time once when the startup
    /// benchmark requested it, then closes so a shell script can time the run.
    fn finish_startup_trace(&mut self, ctx: &egui::Context) {
        if self.startup_logged {
            return;
        }
        self.startup_logged = true;

        let Some(started) = self.startup else {
            return;
        };
        eprintln!(
            "startup first-frame: {:.1} ms; model loaded: {}",
            started.elapsed().as_secs_f64() * 1_000.0,
            self.player.is_some()
        );
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    /// The About window, centred on its first open of the session.
    fn about_window(&mut self, ctx: &egui::Context) {
        if !self.show_about {
            return;
        }

        let mut open_licenses = false;
        let slot = self.popups.slot(Popup::About);
        let (centre, placement) = popup_centre(*slot, true, ctx.current_pass_index() > 0);
        *slot = placement;
        if centre {
            ctx.request_discard("centre the about window");
        }
        centred_window(egui::Window::new("About"), centre, ctx)
            .open(&mut self.show_about)
            .show(ctx, |ui| {
                popup_body(ui);
                ui.heading("listentomyhomework");
                ui.label(format!("Version {} · GPL-3.0-or-later", about::APP_VERSION));
                ui.separator();
                egui::Grid::new("about_versions")
                    .num_columns(2)
                    .spacing([16.0, 4.0])
                    .show(ui, |ui| {
                        ui.label("Model");
                        ui.label(about::MODEL_NAME);
                        ui.end_row();
                        ui.label("Source");
                        ui.label(about::MODEL_SOURCE);
                        ui.end_row();
                        ui.label("Model pin");
                        ui.monospace(about::model_digest_short());
                        ui.end_row();
                        ui.label("ONNX Runtime");
                        ui.label(format!(
                            "{} (ort {})",
                            about::ONNX_RUNTIME_VERSION,
                            about::ORT_VERSION
                        ));
                        ui.end_row();
                        ui.label("PDFium");
                        ui.label(format!(
                            "{} ({})",
                            about::PDFIUM_VERSION,
                            about::PDFIUM_RELEASE
                        ));
                        ui.end_row();
                    });
                ui.separator();
                if ui.button("Licenses and notices").clicked() {
                    open_licenses = true;
                }
            });
        if open_licenses {
            self.show_licenses = true;
        }
    }

    fn license_window(&mut self, ctx: &egui::Context) {
        let mut open = self.show_licenses;
        let mut view = self.license_view;
        let slot = self.popups.slot(Popup::Licenses);
        let (centre, placement) = popup_centre(*slot, true, ctx.current_pass_index() > 0);
        *slot = placement;
        if centre {
            ctx.request_discard("centre the licenses window");
        }

        centred_window(egui::Window::new("Licenses and notices"), centre, ctx)
            .open(&mut open)
            .show(ctx, |ui| {
                popup_body(ui);
                ui.horizontal(|ui| {
                    for (candidate, label) in [
                        (LicenseView::Application, "Application"),
                        (LicenseView::ThirdParty, "Third-party notices"),
                        (LicenseView::Model, "Kokoro model"),
                        (LicenseView::Pdfium, "PDFium"),
                    ] {
                        if ui.selectable_label(view == candidate, label).clicked() {
                            view = candidate;
                        }
                    }
                });
                ui.separator();

                match view {
                    LicenseView::Application => license_text(ui, about::APPLICATION_LICENSE),
                    LicenseView::ThirdParty => license_text(ui, about::THIRD_PARTY_NOTICES),
                    LicenseView::Model => model_license(ui),
                    LicenseView::Pdfium => pdfium_license(ui),
                }
            });

        self.license_view = view;
        self.show_licenses = open;
    }
}

fn license_text(ui: &mut egui::Ui, text: &str) {
    egui::ScrollArea::vertical()
        .max_height(480.0)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add(
                egui::Label::new(egui::RichText::new(text).monospace())
                    .selectable(true)
                    .wrap(),
            );
        });
}

fn model_license(ui: &mut egui::Ui) {
    ui.heading(about::MODEL_NAME);
    ui.label(format!("License: {MODEL_LICENSE}"));
    ui.hyperlink_to("Upstream license and provenance", MODEL_LICENSE_URL);
    ui.separator();
    ui.label(format!("Source: {}", about::MODEL_SOURCE));
    ui.label(
        "The ONNX model and eight voice packs are downloaded on request and pinned by \
         URL, byte size, and SHA-256 in src/model_assets.rs.",
    );
    ui.label("Model SHA-256:");
    ui.monospace(about::model_digest());
}

fn pdfium_license(ui: &mut egui::Ui) {
    ui.heading(format!("PDFium {}", about::PDFIUM_VERSION));
    ui.label(format!("Release: {}", about::PDFIUM_RELEASE));
    ui.label(format!("License: {}", about::PDFIUM_LICENSE));
    ui.hyperlink_to("Upstream license", about::PDFIUM_LICENSE_URL);
    ui.separator();
    ui.label(
        "The install script copies the PDFium license and its bundled-dependency licenses \
         beside the library.",
    );
}

fn megabytes(bytes: u64) -> String {
    format!("{:.1} MB", bytes as f64 / 1_000_000.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pdf::{PdfBox, PdfChar, PdfPage};

    struct TestTextDocument(Vec<String>);

    impl Document for TestTextDocument {
        fn paragraphs(&self) -> &[String] {
            &self.0
        }
    }

    fn key_event(key: egui::Key, modifiers: egui::Modifiers) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }
    }

    fn test_record(format: Format) -> DocumentRecord {
        DocumentRecord {
            id: 0,
            path: String::new(),
            content_hash: String::new(),
            format,
            title: String::new(),
            added_at: 0,
        }
    }

    fn pdf_test_page(lines: &[&str]) -> PdfPage {
        let font_size = 12.0;
        let mut chars = Vec::new();
        for (row, text) in lines.iter().enumerate() {
            let baseline = 700.0 - row as f32 * 18.0;
            let mut x = 72.0;
            for character in text.chars() {
                chars.push(PdfChar {
                    text: character,
                    bounds: PdfBox {
                        left: x,
                        bottom: baseline,
                        right: x + 6.0,
                        top: baseline + font_size,
                    },
                    origin_x: x,
                    origin_y: baseline,
                    font_size,
                    rotation_degrees: 0.0,
                });
                x += 6.0;
            }
        }
        PdfPage {
            text: lines.join("\n"),
            chars,
            width: 612.0,
            height: 792.0,
            structure_order: None,
        }
    }

    fn pdf_blank_page() -> PdfPage {
        PdfPage {
            text: String::new(),
            chars: Vec::new(),
            width: 612.0,
            height: 792.0,
            structure_order: None,
        }
    }

    fn pdf_test_app(pages: &[PdfPage]) -> ReaderApp {
        let pdf = PdfReaderDocument::from_pages(pages).expect("pdf test document");
        let count = pdf.paragraphs().len();
        let mut app = ReaderApp {
            current: Some(OpenDocument {
                record: test_record(Format::Pdf),
                content: Some(Box::new(pdf)),
            }),
            ..ReaderApp::default()
        };
        app.reading.open(count);
        app
    }

    fn text_test_app(paragraphs: Vec<String>) -> ReaderApp {
        let count = paragraphs.len();
        let mut app = ReaderApp {
            current: Some(OpenDocument {
                record: test_record(Format::Txt),
                content: Some(Box::new(TestTextDocument(paragraphs))),
            }),
            ..ReaderApp::default()
        };
        app.reading.open(count);
        app
    }

    #[test]
    fn speaker_click_mutes_and_restores_the_last_level() {
        assert_eq!(toggle_volume(0.8, 0.8), 0.0);
        assert!((toggle_volume(0.0, 0.8) - 0.8).abs() < f32::EPSILON);
        assert!((toggle_volume(0.0, 1.0) - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn speaker_click_never_restores_silence() {
        // A stored zero uncovers the 1% floor so unmute always makes a sound.
        assert!(toggle_volume(0.0, 0.0) > 0.0);
        assert!((toggle_volume(0.0, -1.0) - 0.01).abs() < f32::EPSILON);
    }

    #[test]
    fn popup_centres_on_the_first_open_and_through_the_rerun_pass() {
        // Closed so far, opens now: centre and wait for the re-run.
        let (centre, state) = popup_centre(PopupPlacement::default(), true, false);
        assert!(centre);
        assert!(state.pending);
        assert!(state.shown);

        // egui discards and runs again: still centre, then stop.
        let (centre, state) = popup_centre(state, true, true);
        assert!(centre);
        assert!(!state.pending);
    }

    #[test]
    fn popup_never_recentres_after_the_first_completed_frame() {
        let (_, state) = popup_centre(PopupPlacement::default(), true, false);
        let (_, state) = popup_centre(state, true, true);
        let (centre, _) = popup_centre(state, true, false);
        assert!(!centre);
    }

    #[test]
    fn popup_reopen_in_the_same_session_keeps_the_dragged_spot() {
        let (_, state) = popup_centre(PopupPlacement::default(), true, false);
        let (_, state) = popup_centre(state, true, true);
        let (_, state) = popup_centre(state, false, false);
        let (centre, _) = popup_centre(state, true, false);
        assert!(!centre);
    }

    #[test]
    fn popup_that_stays_closed_never_centres() {
        let (centre, state) = popup_centre(PopupPlacement::default(), false, false);
        assert!(!centre);
        assert!(!state.shown);
        assert!(!state.pending);
    }

    #[test]
    fn dark_raster_maps_paper_and_ink_into_the_theme_range() {
        let mut rgba = vec![
            255, 255, 255, 255, // white paper
            0, 0, 0, 255, // black ink
            0, 0, 255, 40, // coloured mark with transparency
        ];

        remap_page_to_dark(&mut rgba);

        assert_eq!(&rgba[0..3], &DARK_PAGE_BG);
        assert_eq!(rgba[3], 255);
        assert_eq!(&rgba[4..7], &DARK_PAGE_INK);
        assert_eq!(rgba[7], 255);
        assert_eq!(rgba[11], 40, "alpha stays untouched");
        assert!(
            rgba[10] > rgba[8] && rgba[10] > rgba[9],
            "hue survives the lightness flip"
        );
    }

    #[test]
    fn a_blank_dark_page_sits_inside_the_ink_range() {
        let mut rgba = vec![255u8; 4 * 64];
        remap_page_to_dark(&mut rgba);

        let (pixels, _) = rgba.as_chunks::<4>();
        for pixel in pixels {
            for channel in &pixel[0..3] {
                assert!(
                    *channel >= DARK_PAGE_BG[0] && *channel <= DARK_PAGE_INK[0],
                    "channel {channel} outside the dark page range"
                );
            }
        }
    }

    #[test]
    fn ctrl_c_clipboard_event_counts_as_copy() {
        let ctx = egui::Context::default();
        let app = ReaderApp::default();
        ctx.begin_pass(egui::RawInput {
            events: vec![egui::Event::Copy],
            ..Default::default()
        });

        assert!(app.copy_shortcut_pressed(&ctx));

        let mut output = ctx.end_pass();
        output.textures_delta.clear();
    }

    #[test]
    fn a_remapped_copy_action_ignores_the_default_clipboard_event() {
        let ctx = egui::Context::default();
        let mut app = ReaderApp::default();
        app.keymap
            .bind(Action::Copy, Binding::plain(egui::Key::Y))
            .unwrap();
        ctx.begin_pass(egui::RawInput {
            events: vec![egui::Event::Copy],
            ..Default::default()
        });

        assert!(!app.copy_shortcut_pressed(&ctx));

        let mut output = ctx.end_pass();
        output.textures_delta.clear();
    }

    #[test]
    fn a_focused_text_edit_blocks_reader_shortcuts() {
        let ctx = egui::Context::default();
        let mut text = String::new();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.text_edit_singleline(&mut text).request_focus();
        });
        output.textures_delta.clear();

        assert!(ctx.text_edit_focused());
        assert!(!ReaderApp::default().reader_keys_active(&ctx));
    }

    #[test]
    fn escape_that_cancels_a_field_does_not_fire_reader_shortcuts() {
        let ctx = egui::Context::default();
        let mut text = String::new();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.text_edit_singleline(&mut text).request_focus();
        });
        output.textures_delta.clear();
        assert!(ctx.text_edit_focused());

        let mut app = ReaderApp {
            text_focus_last_frame: true,
            ..ReaderApp::default()
        };

        let mut output = ctx.run_ui(
            egui::RawInput {
                events: vec![egui::Event::Key {
                    key: egui::Key::Escape,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::default(),
                }],
                ..Default::default()
            },
            |ui| {
                ui.text_edit_singleline(&mut text);
            },
        );
        output.textures_delta.clear();

        assert!(!ctx.text_edit_focused());
        assert!(!app.reader_keys_active(&ctx));

        app.text_focus_last_frame = ctx.text_edit_focused();
        assert!(app.reader_keys_active(&ctx));
    }

    #[test]
    fn reader_shortcuts_stay_active_without_text_focus() {
        let ctx = egui::Context::default();

        assert!(!ctx.text_edit_focused());
        assert!(ReaderApp::default().reader_keys_active(&ctx));
    }

    #[test]
    fn speed_steps_clamp_to_the_supported_range() {
        assert_eq!(stepped_speed(100, SPEED_STEP_PERCENT), 125);
        assert_eq!(stepped_speed(100, -SPEED_STEP_PERCENT), 75);
        assert_eq!(stepped_speed(200, SPEED_STEP_PERCENT), 200);
        assert_eq!(stepped_speed(50, -SPEED_STEP_PERCENT), 50);
        assert_eq!(stepped_speed(75, SPEED_STEP_PERCENT), 100);
    }

    #[test]
    fn speed_draft_is_only_committed_when_it_differs() {
        assert_eq!(pending_speed(125, 100), Some(125));
        assert_eq!(pending_speed(100, 100), None);
    }

    #[test]
    fn first_run_uses_the_default_voice_blend() {
        let app = ReaderApp::default();

        assert_eq!(app.voice, DEFAULT_VOICE_BLEND);
        assert_eq!(
            VoiceMix::parse(&app.voice).unwrap().components().len(),
            AVAILABLE_VOICES.len()
        );
    }

    #[test]
    fn voice_labels_show_default_and_custom_blends() {
        assert_eq!(voice_label(DEFAULT_VOICE_BLEND), "Default");
        assert_eq!(voice_label("af_heart"), "af_heart");
    }

    #[test]
    fn active_reveal_prefers_the_spoken_word_then_the_cursor_word() {
        let paragraphs = vec!["alpha beta gamma".to_owned()];
        let spoken = PlaybackPosition {
            paragraph: 0,
            source: 6..10,
        };
        assert_eq!(
            active_reveal(Some(&spoken), Some(0), Some(0), &paragraphs, true),
            Some(Reveal {
                paragraph: 0,
                range: Some(6..10)
            })
        );

        let generating = PlaybackPosition {
            paragraph: 0,
            source: 0..0,
        };
        assert_eq!(
            active_reveal(Some(&generating), Some(0), Some(2), &paragraphs, true),
            Some(Reveal {
                paragraph: 0,
                range: Some(11..16)
            })
        );
        assert_eq!(
            active_reveal(None, Some(0), Some(1), &paragraphs, true).map(|reveal| reveal.range),
            Some(Some(6..10))
        );
        assert_eq!(
            active_reveal(None, Some(0), None, &paragraphs, true).map(|reveal| reveal.range),
            Some(None)
        );
        assert_eq!(active_reveal(None, None, Some(0), &paragraphs, true), None);
    }

    #[test]
    fn a_manual_jump_returns_follow_to_the_browse_cursor() {
        let paragraphs = vec!["alpha beta gamma".to_owned()];
        let spoken = PlaybackPosition {
            paragraph: 0,
            source: 6..10,
        };

        assert_eq!(
            active_reveal(Some(&spoken), Some(0), Some(2), &paragraphs, false),
            Some(Reveal {
                paragraph: 0,
                range: Some(11..16)
            }),
            "audio-follow off must ignore the spoken word"
        );
    }

    #[test]
    fn audio_follow_starts_on() {
        assert!(ReaderApp::default().audio_follow);
    }

    #[test]
    fn the_spoken_word_maps_to_the_cursor_word() {
        let text = "alpha beta gamma";

        assert_eq!(spoken_word_index(text, &(6..10)), Some(1));
        assert_eq!(spoken_word_index(text, &(7..10)), Some(1));
        assert_eq!(spoken_word_index(text, &(11..16)), Some(2));
        assert_eq!(
            spoken_word_index(text, &(0..0)),
            None,
            "generating has no word yet"
        );
    }

    #[test]
    fn g_and_shift_g_reach_the_document_edges_and_release_audio_follow() {
        let press = |key: egui::Key, modifiers: egui::Modifiers, reverse: bool| {
            let ctx = egui::Context::default();
            let mut app = ReaderApp::default();
            app.reading.open(12);
            app.audio_follow = true;

            let mut events = Vec::new();
            if modifiers.shift {
                events.push(egui::Event::ModifiersChanged(modifiers));
            }
            events.push(egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers,
            });
            let mut output = ctx.run_ui(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ui| {
                    let request = app.handle_reading_input(ui, 12);
                    if reverse {
                        assert!(matches!(request, Some(ScrollRequest::Bottom)));
                    } else {
                        assert!(matches!(request, Some(ScrollRequest::Offset(0.0))));
                    }
                },
            );
            output.textures_delta.clear();

            assert!(!app.audio_follow, "a manual jump releases audio-follow");
            assert_eq!(
                app.reading.browse_cursor(),
                Some(if reverse { 11 } else { 0 })
            );
        };

        press(egui::Key::G, egui::Modifiers::NONE, false);
        press(egui::Key::G, egui::Modifiers::SHIFT, true);
    }

    #[test]
    fn count_digits_follow_vim_prefix_rules() {
        let mut app = ReaderApp::default();
        let none = egui::Modifiers::NONE;

        assert!(!app.apply_count_events(&[key_event(egui::Key::Num0, none)], false));
        assert!(app.pending_count.is_empty());

        assert!(app.apply_count_events(&[key_event(egui::Key::Num1, none)], false));
        assert_eq!(app.pending_count, "1");
        assert!(app.apply_count_events(&[key_event(egui::Key::Num0, none)], false));
        assert_eq!(app.pending_count, "10");
        assert!(app.apply_count_events(
            &[
                key_event(egui::Key::Num2, none),
                key_event(egui::Key::Num3, none)
            ],
            false
        ));
        assert_eq!(app.pending_count, "1023");

        assert!(app.apply_count_events(&[key_event(egui::Key::Escape, none)], false));
        assert!(app.pending_count.is_empty());
        assert!(!app.apply_count_events(&[key_event(egui::Key::Escape, none)], false));

        assert!(app.apply_count_events(&[key_event(egui::Key::Num2, none)], false));
        assert!(!app.apply_count_events(&[key_event(egui::Key::J, none)], false));
        assert!(app.pending_count.is_empty());

        assert!(app.apply_count_events(&[key_event(egui::Key::Num2, none)], false));
        assert!(!app.apply_count_events(&[key_event(egui::Key::Y, none)], true));
        assert_eq!(app.pending_count, "2");
    }

    #[test]
    fn count_go_jumps_to_pdf_page_and_updates_counter() {
        let mut app = pdf_test_app(&[
            pdf_test_page(&["First page."]),
            pdf_blank_page(),
            pdf_test_page(&["Third page."]),
        ]);
        app.pending_count = "2".to_owned();
        app.audio_follow = true;
        let ctx = egui::Context::default();
        let mut request = None;

        let mut output = ctx.run_ui(
            egui::RawInput {
                events: vec![key_event(egui::Key::G, egui::Modifiers::NONE)],
                ..Default::default()
            },
            |ui| request = app.handle_reading_input(ui, 2),
        );
        output.textures_delta.clear();

        assert!(request.is_none());
        assert!(app.pending_count.is_empty());
        assert_eq!(app.pdf_reveal_page, Some(1));
        assert_eq!(app.pdf_page_override, Some(1));
        assert_eq!(app.pdf_page_counter(), Some((2, 3)));
        assert_eq!(app.reading.browse_cursor(), Some(1));
        assert!(!app.audio_follow);
        assert!(app.follow_suspended);
    }

    #[test]
    fn remapped_go_action_accepts_count_and_out_of_range_stays_put() {
        let mut app = pdf_test_app(&[
            pdf_test_page(&["First page."]),
            pdf_blank_page(),
            pdf_test_page(&["Third page."]),
        ]);
        app.keymap
            .bind(Action::LastParagraph, Binding::plain(egui::Key::Y))
            .unwrap();
        app.pending_count = "3".to_owned();
        let ctx = egui::Context::default();

        let mut output = ctx.run_ui(
            egui::RawInput {
                events: vec![key_event(egui::Key::Y, egui::Modifiers::NONE)],
                ..Default::default()
            },
            |ui| {
                let _ = app.handle_reading_input(ui, 2);
            },
        );
        output.textures_delta.clear();
        assert_eq!(app.pdf_page_override, Some(2));
        assert_eq!(app.pdf_page_counter(), Some((3, 3)));
        assert_eq!(app.reading.browse_cursor(), Some(1));

        app.pending_count = "9".to_owned();
        let ctx = egui::Context::default();
        let mut output = ctx.run_ui(
            egui::RawInput {
                events: vec![key_event(egui::Key::Y, egui::Modifiers::NONE)],
                ..Default::default()
            },
            |ui| {
                let _ = app.handle_reading_input(ui, 2);
            },
        );
        output.textures_delta.clear();
        assert_eq!(
            app.count_notice.as_deref(),
            Some("Page 9 is out of range (1-3).")
        );
        assert_eq!(app.reading.browse_cursor(), Some(1));
    }

    #[test]
    fn count_go_on_non_pdf_stays_put_and_reports_pdf_only() {
        let mut app = text_test_app(vec!["One.".to_owned(), "Two.".to_owned()]);
        app.pending_count = "2".to_owned();
        app.audio_follow = true;
        let ctx = egui::Context::default();

        let mut output = ctx.run_ui(
            egui::RawInput {
                events: vec![key_event(egui::Key::G, egui::Modifiers::NONE)],
                ..Default::default()
            },
            |ui| {
                let _ = app.handle_reading_input(ui, 2);
            },
        );
        output.textures_delta.clear();

        assert_eq!(
            app.count_notice.as_deref(),
            Some("Page numbers are PDF-only.")
        );
        assert_eq!(app.reading.browse_cursor(), Some(0));
        assert!(app.audio_follow);
        assert!(app.pending_count.is_empty());
    }

    #[test]
    fn page_scroll_offset_targets_the_page_top() {
        let offsets = [0.0, 500.0];
        assert_eq!(
            page_scroll_offset(&offsets, 1),
            Some(500.0 + READING_PADDING + PAGE_PADDING_Y)
        );
        assert_eq!(page_scroll_offset(&offsets, 2), None);
    }

    #[test]
    fn character_range_bands_merge_per_line_and_split_on_wrap() {
        let glyph = |left: f32, bottom: f32| PdfBox {
            left,
            bottom,
            right: left + 4.0,
            top: bottom + 8.0,
        };

        let same_line = char_range_bands(vec![glyph(10.0, 100.0), glyph(15.0, 100.0)]);
        assert_eq!(same_line.len(), 1);
        assert_eq!((same_line[0].left, same_line[0].right), (10.0, 19.0));

        let wrapped = char_range_bands(vec![glyph(10.0, 100.0), glyph(12.0, 90.0)]);
        assert_eq!(wrapped.len(), 2);
    }

    #[test]
    fn range_rect_unions_the_visual_line_bands() {
        let rects = [
            egui::Rect::from_min_max(egui::pos2(10.0, 20.0), egui::pos2(40.0, 30.0)),
            egui::Rect::from_min_max(egui::pos2(12.0, 34.0), egui::pos2(20.0, 44.0)),
        ];

        let union = range_rect(rects).unwrap();

        assert_eq!(union.top(), 20.0);
        assert_eq!(union.bottom(), 44.0);
        assert_eq!(union.left(), 10.0);
        assert_eq!(union.right(), 40.0);
    }

    #[test]
    fn current_chapter_index_finds_the_last_chapter_at_or_before_the_cursor() {
        let chapter = |title: &str, paragraph: usize| Chapter {
            title: title.to_owned(),
            depth: 0,
            target: ChapterTarget::Paragraph(paragraph),
        };
        let chapters = vec![chapter("One", 0), chapter("Two", 5), chapter("Three", 10)];

        assert_eq!(
            current_chapter_index(&chapters, Some(ChapterPosition::Paragraph(0))),
            Some(0)
        );
        assert_eq!(
            current_chapter_index(&chapters, Some(ChapterPosition::Paragraph(6))),
            Some(1)
        );
        assert_eq!(
            current_chapter_index(&chapters, Some(ChapterPosition::Paragraph(11))),
            Some(2)
        );
        assert_eq!(current_chapter_index(&chapters, None), None);
    }

    #[test]
    fn search_strip_is_left_anchored_above_the_transport_bar() {
        let screen = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(800.0, 700.0));
        let strip = search_strip_rect(screen);

        assert_eq!(strip.left(), SEARCH_STRIP_MARGIN);
        assert_eq!(strip.width(), SEARCH_STRIP_WIDTH);
        assert!(strip.bottom() <= screen.bottom() - TRANSPORT_HEIGHT);
        assert_eq!(
            strip.bottom(),
            screen.bottom() - TRANSPORT_HEIGHT - SEARCH_STRIP_GAP
        );
    }

    #[test]
    fn transport_layout_keeps_the_seek_track_clear_of_controls() {
        for width in [500.0, 558.0, 650.0, 720.0, 800.0, 1100.0, 1600.0] {
            let rect = egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(width, TRANSPORT_HEIGHT),
            );
            let layout = transport_layout(rect);
            let icon = |center| egui::Rect::from_center_size(center, egui::vec2(34.0, 32.0));
            let speaker =
                egui::Rect::from_center_size(layout.volume_icon_center, egui::vec2(22.0, 20.0));

            assert_eq!(layout.track_rect.left(), rect.left() + TRANSPORT_MARGIN);
            assert_eq!(layout.track_rect.right(), rect.right() - TRANSPORT_MARGIN);
            assert!(layout.track_rect.bottom() <= icon(layout.play_center).top());
            assert!(!layout.track_rect.intersects(icon(layout.play_center)));
            assert!(!layout.track_rect.intersects(speaker));
            assert!(!layout.track_rect.intersects(layout.volume_rect));
            assert_eq!(layout.time_pos.x, rect.center().x);
            assert!(layout.time_pos.y < layout.track_rect.top());
            assert!(!icon(layout.next_center).intersects(speaker));
            assert!(!icon(layout.next_center).intersects(layout.volume_rect));
        }
    }

    #[test]
    fn adjacent_paragraph_moves_one_step_and_stops_at_the_edges() {
        assert_eq!(adjacent_paragraph(1, -1, 3), Some(0));
        assert_eq!(adjacent_paragraph(1, 1, 3), Some(2));
        assert_eq!(adjacent_paragraph(0, -1, 3), None);
        assert_eq!(adjacent_paragraph(2, 1, 3), None);
        assert_eq!(adjacent_paragraph(0, 1, 0), None);
        assert_eq!(adjacent_paragraph(9, -1, 3), Some(1));
    }

    #[test]
    fn word_steps_continue_into_adjacent_paragraphs() {
        let counts = [3, 0, 2];

        assert_eq!(step_word(&counts, 0, Some(2), 1), Some((2, 0)));
        assert_eq!(step_word(&counts, 2, Some(0), -1), Some((0, 2)));
        assert_eq!(step_word(&counts, 0, Some(1), 1), Some((0, 2)));
        assert_eq!(step_word(&counts, 2, Some(1), -1), Some((2, 0)));
    }

    #[test]
    fn word_steps_stop_at_the_document_edges() {
        let counts = [3, 0, 2];

        assert_eq!(step_word(&counts, 0, Some(0), -1), None);
        assert_eq!(step_word(&counts, 2, Some(1), 1), None);
        assert_eq!(step_word(&[0], 0, None, 1), None);
        assert_eq!(step_word(&[], 0, None, 1), None);
    }

    #[test]
    fn word_steps_start_at_the_first_or_last_word_of_the_paragraph() {
        let counts = [3, 2];

        assert_eq!(step_word(&counts, 0, None, 1), Some((0, 0)));
        assert_eq!(step_word(&counts, 1, None, -1), Some((1, 1)));
    }

    #[test]
    fn paragraph_offsets_include_the_gap_between_paragraphs() {
        let offsets = paragraph_offsets(&[100.0, 50.0, 20.0]);

        assert_eq!(offsets, vec![0.0, 108.0, 166.0]);
    }

    #[test]
    fn page_offsets_include_the_gap_between_pages() {
        let offsets = page_offsets(&[100.0, 50.0]);

        assert_eq!(offsets, vec![0.0, 144.0]);
    }

    #[test]
    fn the_visible_range_includes_one_paragraph_beyond_the_padding() {
        let heights = [100.0; 4];
        let offsets = paragraph_offsets(&heights);

        assert_eq!(first_visible_paragraph(&offsets, &heights, 100.0), 0);
        assert_eq!(last_visible_paragraph(&offsets, 300.0, heights.len()), 4);
    }

    #[test]
    fn paragraph_heights_scale_with_the_font_and_are_estimated_once() {
        let paragraphs = vec![
            "A short paragraph.".to_owned(),
            "Another paragraph.".to_owned(),
        ];
        let mut heights = Vec::new();
        let mut font_size = 0.0;
        let mut width = 0.0;

        sync_paragraph_heights(
            &mut heights,
            &mut font_size,
            &mut width,
            &paragraphs,
            16.0,
            800.0,
            20.0,
        );
        let at_default = heights.clone();
        assert!(at_default.iter().all(|height| *height > 0.0));

        sync_paragraph_heights(
            &mut heights,
            &mut font_size,
            &mut width,
            &paragraphs,
            32.0,
            800.0,
            40.0,
        );
        for (scaled, original) in heights.iter().zip(&at_default) {
            assert!((scaled - original * 2.0).abs() < f32::EPSILON);
        }
    }

    #[test]
    fn epub_playback_schedule_covers_every_speech_paragraph() {
        let document = crate::epub_reader::EpubReaderDocument::open(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/epub/multi.epub"),
        )
        .unwrap();
        let schedule = playback_schedule(&document);

        for (paragraph, text) in document.paragraphs().iter().enumerate() {
            let blocks = schedule
                .iter()
                .filter(|block| block.paragraph == paragraph)
                .collect::<Vec<_>>();
            assert!(!blocks.is_empty(), "paragraph {paragraph} is spoken");

            for block in blocks {
                let source = text
                    .chars()
                    .skip(block.source.start)
                    .take(block.text.chars().count())
                    .collect::<String>();
                assert_eq!(source, block.text);
            }
        }

        assert!(
            schedule
                .iter()
                .all(|block| block.paragraph < document.paragraphs().len())
        );
    }

    #[test]
    fn a_mouse_wheel_delta_suspends_outline_follow_until_navigation() {
        assert!(wheel_suspends_follow(12.0));
        assert!(wheel_suspends_follow(-12.0));
        assert!(!wheel_suspends_follow(0.0));
    }

    #[test]
    fn thread_presets_are_shares_of_the_usable_pool() {
        assert_eq!(thread_preset_count(7, 25), 2);
        assert_eq!(thread_preset_count(7, 50), 4);
        assert_eq!(thread_preset_count(7, 75), 5);
        assert_eq!(thread_preset_count(7, 100), 7);
        assert_eq!(thread_preset_count(0, 25), 1);
    }

    #[test]
    fn an_opening_popup_lands_at_the_content_centre() {
        let ctx = egui::Context::default();
        let mut app = ReaderApp {
            show_about: true,
            ..ReaderApp::default()
        };
        // First frame opens the window and requests a discard; `run_ui` then
        // runs the re-run pass, where the centred position is applied.
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 800.0),
            )),
            ..Default::default()
        };
        let mut seen = None;
        let mut output = ctx.run_ui(input, |ui| {
            app.about_window(ui.ctx());
            seen = ui.ctx().memory(|memory| {
                memory
                    .layer_ids()
                    .find_map(|layer| memory.area_rect(layer.id))
            });
        });
        output.textures_delta.clear();

        let rect = seen.expect("the About window is remembered");
        let centre = ctx.content_rect().center();
        assert!(
            (rect.center() - centre).length() < 2.0,
            "About centre {:?} is not near {:?}",
            rect.center(),
            centre
        );
    }

    #[test]
    fn a_reopened_popup_keeps_its_remembered_position() {
        let ctx = egui::Context::default();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 800.0),
            )),
            ..Default::default()
        };
        let mut app = ReaderApp {
            show_about: true,
            ..ReaderApp::default()
        };

        // Two frames: the opening frame with its discard, then a settled one.
        for _ in 0..2 {
            let mut output = ctx.run_ui(input.clone(), |ui| app.about_window(ui.ctx()));
            output.textures_delta.clear();
        }

        // Close for a frame, then reopen: no centring is requested, so egui
        // keeps the rect it remembers for the session.
        app.show_about = false;
        let mut output = ctx.run_ui(input.clone(), |ui| app.about_window(ui.ctx()));
        output.textures_delta.clear();
        app.show_about = true;
        let (centres, _) = popup_centre(*app.popups.slot(Popup::About), true, false);
        assert!(!centres);
    }

    /// Records the centred rect of every popup for the manual script. Run with
    /// `cargo test --lib -- --ignored --nocapture popup_geometry`.
    /// Records the centred rect of every popup for the manual script. Run with
    /// `cargo test --lib -- --ignored --nocapture popup_geometry`.
    #[test]
    fn scratch_pivot_test() {
        let ctx = egui::Context::default();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1600.0, 1000.0),
            )),
            ..Default::default()
        };
        for pass in 0..2 {
            let mut warm = ctx.run_ui(input.clone(), |_ui| {});
            warm.textures_delta.clear();
            let mut seen = None;
            let mut out = ctx.run_ui(input.clone(), |ui| {
                let inner = egui::Window::new("scratch")
                    .pivot(egui::Align2::CENTER_CENTER)
                    .current_pos(ui.ctx().content_rect().center())
                    .show(ui.ctx(), |ui| {
                        ui.label("x".repeat(200));
                    });
                seen = inner.map(|inner| inner.response.rect).or_else(|| {
                    ctx.memory(|m| {
                        m.layer_ids().find_map(|l| {
                            (l.order == egui::Order::Middle)
                                .then(|| m.area_rect(l.id))
                                .flatten()
                        })
                    })
                });
            });
            out.textures_delta.clear();
            println!("scratch frame {pass}: {seen:?}");
        }
    }

    #[test]
    #[ignore = "prints geometry for the manual window-centering script"]
    fn popup_geometry_for_the_manual_script() {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1600.0, 1000.0),
            )),
            ..Default::default()
        };
        type Show = fn(&mut ReaderApp, &egui::Context);
        let windows: [(&str, Show); 4] = [
            ("About", |app, ctx| app.about_window(ctx)),
            ("Licenses", |app, ctx| {
                app.show_licenses = true;
                app.license_window(ctx);
            }),
            ("Settings", |app, ctx| {
                app.show_settings = true;
                app.settings_window(ctx);
            }),
            ("Bookmarks", |app, ctx| {
                app.show_bookmarks = true;
                app.bookmark_overlay(ctx);
            }),
        ];
        for (name, show) in windows {
            let ctx = egui::Context::default();
            let mut app = ReaderApp {
                show_about: name == "About",
                ..ReaderApp::default()
            };
            let mut seen = None;
            for _ in 0..2 {
                let mut output = ctx.run_ui(input.clone(), |ui| {
                    show(&mut app, ui.ctx());
                    seen = ui.ctx().memory(|memory| {
                        memory.layer_ids().find_map(|layer| {
                            (layer.order == egui::Order::Middle)
                                .then(|| memory.area_rect(layer.id))
                                .flatten()
                        })
                    });
                });
                output.textures_delta.clear();
            }
            match seen {
                Some(rect) => println!(
                    "{name}: centre ({:.0}, {:.0}), size {:.0}x{:.0}, content centre ({:.0}, {:.0})",
                    rect.center().x,
                    rect.center().y,
                    rect.width(),
                    rect.height(),
                    ctx.content_rect().center().x,
                    ctx.content_rect().center().y
                ),
                None => println!("{name}: no window shown"),
            }
        }
    }

    #[test]
    fn every_popup_opens_at_the_shared_size() {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1600.0, 1000.0),
            )),
            ..Default::default()
        };
        for tab in [
            SettingsTab::Keybinds,
            SettingsTab::Help,
            SettingsTab::Playback,
            SettingsTab::Pronunciation,
            SettingsTab::Highlights,
            SettingsTab::Model,
        ] {
            let ctx = egui::Context::default();
            let mut app = ReaderApp {
                show_settings: true,
                settings_tab: tab,
                ..ReaderApp::default()
            };
            for _ in 0..2 {
                let mut output = ctx.run_ui(input.clone(), |ui| app.settings_window(ui.ctx()));
                output.textures_delta.clear();
            }
            let size = ctx
                .memory(|memory| {
                    memory.layer_ids().find_map(|layer| {
                        (layer.order == egui::Order::Middle)
                            .then(|| memory.area_rect(layer.id))
                            .flatten()
                    })
                })
                .expect("the Settings window is remembered")
                .size();
            assert_eq!(size, POPUP_SIZE, "a Settings tab is not the standard size");
        }
        let ctx = egui::Context::default();
        let mut app = ReaderApp {
            show_about: true,
            ..ReaderApp::default()
        };
        for _ in 0..2 {
            let mut output = ctx.run_ui(input.clone(), |ui| app.about_window(ui.ctx()));
            output.textures_delta.clear();
        }
        let size = ctx
            .memory(|memory| {
                memory.layer_ids().find_map(|layer| {
                    (layer.order == egui::Order::Middle)
                        .then(|| memory.area_rect(layer.id))
                        .flatten()
                })
            })
            .expect("the About window is remembered")
            .size();
        assert_eq!(size, POPUP_SIZE, "About is not the standard size");
    }

    #[test]
    fn the_contents_sidebar_paints_without_a_document() {
        let ctx = egui::Context::default();
        let mut app = ReaderApp {
            show_chapters: true,
            ..ReaderApp::default()
        };

        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            app.chapter_sidebar(ui.ctx());
        });

        assert!(app.show_chapters);
        output.textures_delta.clear();
    }

    #[test]
    fn the_current_chapter_is_the_last_one_at_or_before_the_cursor() {
        let chapters = [
            Chapter {
                title: "One".to_owned(),
                depth: 0,
                target: ChapterTarget::Paragraph(0),
            },
            Chapter {
                title: "Two".to_owned(),
                depth: 0,
                target: ChapterTarget::Paragraph(10),
            },
            Chapter {
                title: "Three".to_owned(),
                depth: 0,
                target: ChapterTarget::Paragraph(20),
            },
        ];
        let current = Some(ChapterPosition::Paragraph(15));

        assert!(!chapter_is_current(&chapters, 0, current));
        assert!(chapter_is_current(&chapters, 1, current));
        assert!(!chapter_is_current(&chapters, 2, current));
        assert!(!chapter_is_current(&chapters, 1, None));
    }

    #[test]
    fn follow_scroll_stays_put_while_the_outline_is_visible() {
        assert_eq!(follow_scroll(0.0, 400.0, 100.0, 160.0, 1, 2_000.0), None);
    }

    #[test]
    fn follow_scroll_advances_a_page_when_the_outline_leaves_the_view() {
        let down = follow_scroll(0.0, 400.0, 420.0, 480.0, 1, 2_000.0).unwrap();
        assert_eq!(down, 400.0);

        let up = follow_scroll(1_000.0, 400.0, 500.0, 560.0, -1, 2_000.0).unwrap();
        assert_eq!(up, 176.0);
    }

    #[test]
    fn line_edges_pick_the_first_and_last_word_of_the_row() {
        egui::__run_test_ui(|ui| {
            let text = "one two three four";
            let galley = ui.painter().layout(
                text.to_owned(),
                egui::FontId::proportional(14.0),
                egui::Color32::WHITE,
                1_000.0,
            );
            let words = word_ranges(text);

            assert_eq!(
                line_edge_word(&galley, &words, Some(1), LineEdge::Start),
                Some(0)
            );
            assert_eq!(
                line_edge_word(&galley, &words, Some(1), LineEdge::End),
                Some(3)
            );
            assert_eq!(
                line_edge_word(&galley, &words, None, LineEdge::Start),
                Some(0)
            );
        });
    }

    #[test]
    fn adjacent_chapter_moves_to_the_nearest_target_without_wrapping() {
        let targets = [
            ChapterPosition::Paragraph(0),
            ChapterPosition::Paragraph(2),
            ChapterPosition::Paragraph(5),
        ];

        assert_eq!(
            adjacent_chapter(&targets, Some(ChapterPosition::Paragraph(0)), 1),
            Some(ChapterPosition::Paragraph(2))
        );
        assert_eq!(
            adjacent_chapter(&targets, Some(ChapterPosition::Paragraph(3)), -1),
            Some(ChapterPosition::Paragraph(2))
        );
        assert_eq!(
            adjacent_chapter(&targets, Some(ChapterPosition::Paragraph(1)), 1),
            Some(ChapterPosition::Paragraph(2))
        );
        assert_eq!(
            adjacent_chapter(&targets, Some(ChapterPosition::Paragraph(0)), -1),
            None
        );
        assert_eq!(
            adjacent_chapter(&targets, Some(ChapterPosition::Paragraph(5)), 1),
            None
        );
        assert_eq!(
            adjacent_chapter(&targets, None, 1),
            Some(ChapterPosition::Paragraph(0))
        );
        assert_eq!(adjacent_chapter(&[], None, 1), None);
    }

    #[test]
    fn chapter_positions_sort_and_drop_duplicate_targets() {
        let chapters = [
            Chapter {
                title: "Later".to_owned(),
                depth: 0,
                target: ChapterTarget::Paragraph(4),
            },
            Chapter {
                title: "Earlier".to_owned(),
                depth: 0,
                target: ChapterTarget::Paragraph(1),
            },
            Chapter {
                title: "Duplicate".to_owned(),
                depth: 1,
                target: ChapterTarget::Paragraph(1),
            },
        ];

        assert_eq!(
            chapter_positions(&chapters),
            [ChapterPosition::Paragraph(1), ChapterPosition::Paragraph(4)]
        );
    }

    #[test]
    fn play_target_captures_the_word_before_the_cursor_moves() {
        struct TestDocument(Vec<String>);
        impl Document for TestDocument {
            fn paragraphs(&self) -> &[String] {
                &self.0
            }
        }

        let text = "one two three".to_owned();
        let mut app = ReaderApp {
            current: Some(OpenDocument {
                record: DocumentRecord {
                    id: 0,
                    path: String::new(),
                    content_hash: String::new(),
                    format: Format::Txt,
                    title: String::new(),
                    added_at: 0,
                },
                content: Some(Box::new(TestDocument(vec![
                    text.clone(),
                    "later paragraph".to_owned(),
                ]))),
            }),
            ..ReaderApp::default()
        };
        app.reading.open(2);
        app.reading.set_cursor(0, Some(1));

        let captured = app.play_target().expect("cursor target");
        app.reading.set_cursor(1, None);
        let moved = app.play_target().expect("moved cursor target");

        assert_eq!(captured.paragraph, 0);
        assert_eq!(
            captured.source,
            Some(word_ranges(&text)[1].start),
            "the clicked word offset is captured"
        );
        assert_eq!(moved.paragraph, 1);
    }

    #[test]
    fn pronunciation_reload_requires_valid_changed_text() {
        let empty = PronunciationMap::default().digest();
        let (mapped, _) = PronunciationMap::parse("nastenka = Nah-STEN-kuh").unwrap();
        let mapped = mapped.digest();

        assert!(!pronunciation_reload_ready("", None, &empty));
        assert!(!pronunciation_reload_ready("nastenka?", None, &empty));
        assert!(!pronunciation_reload_ready(
            "  NASTENKA = Nah-STEN-kuh  \n",
            None,
            &mapped
        ));
        assert!(pronunciation_reload_ready(
            "nastenka = Nah-STEN-kuh",
            None,
            &empty
        ));
        assert!(pronunciation_reload_ready(
            "nastenka = Nah-STEN-kuh",
            Some(empty.as_str()),
            &mapped
        ));
        assert!(!pronunciation_reload_ready(
            "nastenka = Nah-STEN-kuh",
            Some(mapped.as_str()),
            &mapped
        ));
    }

    #[test]
    fn reload_without_a_player_updates_the_saved_map_for_next_playback() {
        let mut app = ReaderApp::default();
        let normalized = app
            .save_pronunciation_text("  Nastenka = Nah-STEN-kuh  ")
            .expect("valid map saves");

        assert_eq!(normalized, "nastenka = Nah-STEN-kuh");
        assert_eq!(app.pronunciation_text, normalized);
        assert_eq!(
            app.pronunciations.digest(),
            PronunciationMap::parse(&normalized).unwrap().0.digest()
        );
        assert_eq!(app.pronunciation_error, None);
        assert_eq!(app.notice.as_deref(), Some("Pronunciation reloaded."));
        assert!(!app.pronunciation_reload_enabled(&normalized));

        let previous = app.pronunciations.digest();
        assert!(app.save_pronunciation_text("nastenka = nah?").is_none());
        assert!(app.pronunciation_error.is_some());
        assert_eq!(app.pronunciations.digest(), previous);
    }

    #[test]
    fn a_document_load_blocks_reader_input_and_reports_loading() {
        let (release, gate) = std::sync::mpsc::channel::<()>();
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/epub/single.epub");
        let mut app = ReaderApp::default();
        let generation = app.loading_document.begin(move || {
            let _ = gate.recv();
            let document = EpubReaderDocument::open(&path).map_err(|error| error.to_string())?;
            Ok(LoadedEpub {
                path,
                content_hash: String::new(),
                document,
            })
        });
        app.pending_document = Some(PendingDocument { generation, now: 0 });
        let ctx = egui::Context::default();

        assert!(app.loading_document.is_active());
        assert!(!app.document_input_active(&ctx));
        assert_eq!(app.loading_overlay_label(), Some("Loading document…"));

        release.send(()).unwrap();
    }

    #[test]
    fn a_pending_pdf_action_reports_loading_pages() {
        let app = ReaderApp {
            pending_pdf: Some(PendingPdfAction::Bookmarks),
            ..ReaderApp::default()
        };

        assert_eq!(app.loading_overlay_label(), Some("Loading pages…"));
        assert!(!app.document_input_active(&egui::Context::default()));
    }

    #[test]
    fn start_spinner_waits_for_the_delay_and_respects_the_minimum() {
        assert_eq!(
            spin_should_show(false, true, Duration::from_millis(100), Duration::ZERO),
            Some(false)
        );
        assert_eq!(
            spin_should_show(false, true, START_SPINNER_DELAY, Duration::ZERO),
            Some(true)
        );
        assert_eq!(
            spin_should_show(false, false, START_SPINNER_DELAY, Duration::ZERO),
            None,
            "a start that already produced audio never shows a spinner"
        );
        assert_eq!(
            spin_should_show(true, false, START_SPINNER_MIN, Duration::from_millis(200)),
            Some(true),
            "a shown spinner holds through the minimum"
        );
        assert_eq!(
            spin_should_show(true, false, START_SPINNER_MIN, START_SPINNER_MIN),
            None,
            "the minimum has passed once audio is playing"
        );
        assert_eq!(
            spin_should_show(true, true, START_SPINNER_MIN, Duration::from_secs(2)),
            Some(true),
            "generation keeps the spinner past the minimum"
        );
    }

    #[test]
    fn start_spinner_minimum_counts_from_when_it_becomes_visible() {
        assert_eq!(
            spin_should_show(true, false, START_SPINNER_MIN, Duration::from_millis(100)),
            Some(true),
            "only 100 ms of visible time has elapsed"
        );
        assert_eq!(
            spin_should_show(
                true,
                false,
                START_SPINNER_MIN + Duration::from_millis(100),
                START_SPINNER_MIN
            ),
            None,
            "the minimum is measured from the first visible frame"
        );
    }

    #[test]
    fn a_pending_player_owns_the_playbar_spinner() {
        let app = ReaderApp {
            pending_playback: Some(PendingPlayback {
                generation: 1,
                target: StartTarget {
                    paragraph: 0,
                    source: None,
                },
                schedule: Vec::new(),
                content_hash: String::new(),
                threads: 1,
            }),
            ..ReaderApp::default()
        };

        assert!(app.player_load_pending());
        assert!(app.start_spinner_visible());
        assert_eq!(app.loading_overlay_label(), None);
    }

    #[test]
    fn epub_blocks_paint_at_every_zoom_extreme() {
        let document = crate::epub_reader::EpubReaderDocument::open(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/epub/rich.epub"),
        )
        .unwrap();

        egui::__run_test_ui(|ui| {
            ui.set_width(640.0);
            for font_size in [8.0, 16.0, 40.0] {
                for block in document.blocks() {
                    let rect =
                        egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(640.0, 20.0));
                    let painted = paint_epub_block(
                        ui,
                        block,
                        rect,
                        font_size,
                        false,
                        page_style(false),
                        EpubHighlights::default(),
                    );

                    assert!(painted.rect.height().is_finite());
                    assert!(painted.rect.height() > 0.0);
                }
            }
        });
    }
}
