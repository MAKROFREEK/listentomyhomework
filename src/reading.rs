use std::ops::Range;

const MIN_ZOOM: f32 = 0.5;
const MAX_ZOOM: f32 = 2.5;
const BASE_FONT_SIZE: f32 = 16.0;
const ZOOM_STEP: f32 = 0.1;

pub struct ReadingState {
    browse_cursor: Option<usize>,
    word_cursor: Option<usize>,
    zoom: f32,
    dark: bool,
}

impl Default for ReadingState {
    fn default() -> Self {
        Self {
            browse_cursor: None,
            word_cursor: None,
            zoom: 1.0,
            dark: false,
        }
    }
}

impl ReadingState {
    pub fn open(&mut self, paragraph_count: usize) {
        self.move_to_first(paragraph_count);
    }

    pub fn browse_cursor(&self) -> Option<usize> {
        self.browse_cursor
    }

    pub fn word_cursor(&self) -> Option<usize> {
        self.word_cursor
    }

    pub fn font_size(&self) -> f32 {
        BASE_FONT_SIZE * self.zoom
    }

    pub fn zoom(&self) -> f32 {
        self.zoom
    }

    pub fn is_dark(&self) -> bool {
        self.dark
    }

    pub fn move_browse_cursor(&mut self, delta: isize, paragraph_count: usize) {
        self.word_cursor = None;

        if paragraph_count == 0 {
            self.browse_cursor = None;
            return;
        }

        let current = self.browse_cursor.unwrap_or(0) as isize;
        let last = paragraph_count.saturating_sub(1) as isize;
        self.browse_cursor = Some(current.saturating_add(delta).clamp(0, last) as usize);
    }

    pub fn move_to_first(&mut self, paragraph_count: usize) {
        self.browse_cursor = (paragraph_count > 0).then_some(0);
        self.word_cursor = None;
    }

    pub fn move_to_last(&mut self, paragraph_count: usize) {
        self.browse_cursor = paragraph_count.checked_sub(1);
        self.word_cursor = None;
    }

    pub fn move_word_forward(&mut self, word_count: usize) {
        self.step_word(1, word_count);
    }

    pub fn move_word_back(&mut self, word_count: usize) {
        self.step_word(-1, word_count);
    }

    pub fn move_word_end(&mut self, word_count: usize) {
        self.step_word(1, word_count);
    }

    /// Places the browse cursor on a paragraph and optionally on one of its
    /// words. Used by click-to-play; playback state is untouched.
    pub fn set_cursor(&mut self, paragraph: usize, word: Option<usize>) {
        self.browse_cursor = Some(paragraph);
        self.word_cursor = word;
    }

    /// `Esc` clears the cursor without touching playback.
    pub fn clear_cursor(&mut self) {
        self.browse_cursor = None;
        self.word_cursor = None;
    }

    fn step_word(&mut self, delta: isize, word_count: usize) {
        if word_count == 0 {
            self.word_cursor = None;
            return;
        }

        let last = word_count.saturating_sub(1) as isize;
        self.word_cursor = Some(match self.word_cursor {
            None => 0,
            Some(index) => (index as isize).saturating_add(delta).clamp(0, last) as usize,
        });
    }

    pub fn zoom_in(&mut self) {
        self.zoom = (self.zoom + ZOOM_STEP).min(MAX_ZOOM);
    }

    pub fn zoom_out(&mut self) {
        self.zoom = (self.zoom - ZOOM_STEP).max(MIN_ZOOM);
    }

    pub fn zoom_by(&mut self, factor: f32) {
        if factor.is_finite() && factor > 0.0 {
            self.zoom = (self.zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM);
        }
    }

    pub fn reset_zoom(&mut self) {
        self.zoom = 1.0;
    }

    pub fn toggle_theme(&mut self) {
        self.dark = !self.dark;
    }
}

pub fn word_ranges(text: &str) -> Vec<Range<usize>> {
    let mut ranges = Vec::new();
    let mut start = None;

    for (index, character) in text.chars().enumerate() {
        if character.is_whitespace() {
            if let Some(start) = start.take() {
                ranges.push(start..index);
            }
        } else if start.is_none() {
            start = Some(index);
        }
    }

    if let Some(start) = start {
        ranges.push(start..text.chars().count());
    }

    ranges
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOLERANCE: f32 = 1e-3;

    #[test]
    fn opening_a_document_selects_the_first_paragraph() {
        let mut state = ReadingState::default();
        state.open(3);

        assert_eq!(state.browse_cursor(), Some(0));
    }

    #[test]
    fn empty_documents_have_no_browse_cursor() {
        let mut state = ReadingState::default();
        state.open(0);
        state.move_browse_cursor(1, 0);

        assert_eq!(state.browse_cursor(), None);
    }

    #[test]
    fn browse_cursor_movement_clamps_at_both_ends() {
        let mut state = ReadingState::default();
        state.open(3);

        state.move_browse_cursor(10, 3);
        assert_eq!(state.browse_cursor(), Some(2));

        state.move_browse_cursor(-10, 3);
        assert_eq!(state.browse_cursor(), Some(0));
    }

    #[test]
    fn first_and_last_target_the_document_edges() {
        let mut state = ReadingState::default();
        state.open(4);

        state.move_to_last(4);
        assert_eq!(state.browse_cursor(), Some(3));

        state.move_to_first(4);
        assert_eq!(state.browse_cursor(), Some(0));
    }

    #[test]
    fn word_ranges_split_on_whitespace_and_use_char_offsets() {
        assert_eq!(
            word_ranges("  one  two\tthree\nfour "),
            vec![2..5, 7..10, 11..16, 17..21]
        );
        assert!(word_ranges(" \n\t ").is_empty());
    }

    #[test]
    fn word_cursor_moves_forward_and_clamps_at_the_last_word() {
        let mut state = ReadingState::default();
        state.open(1);

        state.move_word_forward(3);
        assert_eq!(state.word_cursor(), Some(0));

        state.move_word_forward(3);
        assert_eq!(state.word_cursor(), Some(1));

        state.move_word_forward(3);
        assert_eq!(state.word_cursor(), Some(2));

        state.move_word_forward(3);
        assert_eq!(state.word_cursor(), Some(2));
    }

    #[test]
    fn word_cursor_moves_back_and_clamps_at_the_first_word() {
        let mut state = ReadingState::default();
        state.open(1);

        state.move_word_back(3);
        assert_eq!(state.word_cursor(), Some(0));

        state.move_word_forward(3);
        state.move_word_forward(3);
        assert_eq!(state.word_cursor(), Some(2));

        state.move_word_back(3);
        assert_eq!(state.word_cursor(), Some(1));

        state.move_word_back(3);
        assert_eq!(state.word_cursor(), Some(0));

        state.move_word_back(3);
        assert_eq!(state.word_cursor(), Some(0));
    }

    #[test]
    fn word_end_stays_within_the_paragraph() {
        let mut state = ReadingState::default();
        state.open(1);

        state.move_word_end(2);
        assert_eq!(state.word_cursor(), Some(0));

        state.move_word_end(2);
        assert_eq!(state.word_cursor(), Some(1));

        state.move_word_end(2);
        assert_eq!(state.word_cursor(), Some(1));
    }

    #[test]
    fn empty_paragraphs_have_no_word_cursor() {
        let mut state = ReadingState::default();
        state.open(1);

        state.move_word_forward(0);
        assert_eq!(state.word_cursor(), None);

        state.move_word_back(0);
        assert_eq!(state.word_cursor(), None);
    }

    #[test]
    fn paragraph_movement_clears_the_word_cursor() {
        let mut state = ReadingState::default();
        state.open(3);
        state.move_word_forward(2);
        assert_eq!(state.word_cursor(), Some(0));

        state.move_browse_cursor(1, 3);
        assert_eq!(state.word_cursor(), None);

        state.move_word_forward(2);
        state.move_to_first(3);
        assert_eq!(state.word_cursor(), None);

        state.move_word_forward(2);
        state.move_to_last(3);
        assert_eq!(state.word_cursor(), None);
    }

    #[test]
    fn set_cursor_places_paragraph_and_word() {
        let mut state = ReadingState::default();
        state.open(4);

        state.set_cursor(2, Some(3));

        assert_eq!(state.browse_cursor(), Some(2));
        assert_eq!(state.word_cursor(), Some(3));
    }

    #[test]
    fn clearing_the_cursor_leaves_zoom_and_theme_alone() {
        let mut state = ReadingState::default();
        state.open(4);
        state.move_word_forward(3);
        state.zoom_in();

        state.clear_cursor();

        assert_eq!(state.browse_cursor(), None);
        assert_eq!(state.word_cursor(), None);
        assert!((state.font_size() - 17.6).abs() < TOLERANCE);
    }

    #[test]
    fn zoom_steps_reset_and_clamp() {
        let mut state = ReadingState::default();

        state.zoom_in();
        assert!((state.font_size() - 17.6).abs() < TOLERANCE);

        state.reset_zoom();
        assert!((state.font_size() - 16.0).abs() < TOLERANCE);

        for _ in 0..100 {
            state.zoom_in();
        }
        assert!((state.font_size() - 40.0).abs() < TOLERANCE);

        for _ in 0..100 {
            state.zoom_out();
        }
        assert!((state.font_size() - 8.0).abs() < TOLERANCE);
    }

    #[test]
    fn zoom_by_scales_the_font_size() {
        let mut state = ReadingState::default();

        state.zoom_by(1.25);

        assert!((state.font_size() - 20.0).abs() < TOLERANCE);
    }

    #[test]
    fn theme_toggles() {
        let mut state = ReadingState::default();
        let was_dark = state.is_dark();

        state.toggle_theme();

        assert_eq!(state.is_dark(), !was_dark);
    }
}
