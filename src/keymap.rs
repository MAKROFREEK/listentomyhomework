//! Keyboard actions, bindings, conflict checks, and persistence encoding.

use std::collections::BTreeMap;
use std::fmt;

use eframe::egui::{self, Key};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Action {
    Open,
    NextParagraph,
    PreviousParagraph,
    NextWord,
    PreviousWord,
    WordEnd,
    FirstParagraph,
    LastParagraph,
    HalfPageDown,
    HalfPageUp,
    LineStart,
    LineEnd,
    ZoomIn,
    ZoomOut,
    ResetZoom,
    PreviousChapter,
    NextChapter,
    ToggleContents,
    PlayPause,
    Restart,
    SeekBack,
    SeekForward,
    ClearCursor,
    Slower,
    Faster,
    Theme,
    Fullscreen,
    Quit,
    Help,
    Snap,
    ToggleBookmark,
    Search,
    NextMatch,
    PreviousMatch,
    Copy,
}

impl Action {
    pub const ALL: &'static [Action] = &[
        Action::Open,
        Action::NextParagraph,
        Action::PreviousParagraph,
        Action::NextWord,
        Action::PreviousWord,
        Action::WordEnd,
        Action::FirstParagraph,
        Action::LastParagraph,
        Action::HalfPageDown,
        Action::HalfPageUp,
        Action::LineStart,
        Action::LineEnd,
        Action::ZoomIn,
        Action::ZoomOut,
        Action::ResetZoom,
        Action::PreviousChapter,
        Action::NextChapter,
        Action::ToggleContents,
        Action::PlayPause,
        Action::Restart,
        Action::SeekBack,
        Action::SeekForward,
        Action::ClearCursor,
        Action::Slower,
        Action::Faster,
        Action::Theme,
        Action::Fullscreen,
        Action::Quit,
        Action::Help,
        Action::Snap,
        Action::ToggleBookmark,
        Action::Search,
        Action::NextMatch,
        Action::PreviousMatch,
        Action::Copy,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::NextParagraph => "next_paragraph",
            Self::PreviousParagraph => "previous_paragraph",
            Self::NextWord => "next_word",
            Self::PreviousWord => "previous_word",
            Self::WordEnd => "word_end",
            Self::FirstParagraph => "first_paragraph",
            Self::LastParagraph => "last_paragraph",
            Self::HalfPageDown => "half_page_down",
            Self::HalfPageUp => "half_page_up",
            Self::LineStart => "line_start",
            Self::LineEnd => "line_end",
            Self::ZoomIn => "zoom_in",
            Self::ZoomOut => "zoom_out",
            Self::ResetZoom => "reset_zoom",
            Self::PreviousChapter => "previous_chapter",
            Self::NextChapter => "next_chapter",
            Self::ToggleContents => "toggle_contents",
            Self::PlayPause => "play_pause",
            Self::Restart => "restart",
            Self::SeekBack => "seek_back",
            Self::SeekForward => "seek_forward",
            Self::ClearCursor => "clear_cursor",
            Self::Slower => "slower",
            Self::Faster => "faster",
            Self::Theme => "theme",
            Self::Fullscreen => "fullscreen",
            Self::Quit => "quit",
            Self::Help => "help",
            Self::Snap => "snap",
            Self::ToggleBookmark => "toggle_bookmark",
            Self::Search => "search",
            Self::NextMatch => "next_match",
            Self::PreviousMatch => "previous_match",
            Self::Copy => "copy",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|action| action.id() == id)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Open => "Open document",
            Self::NextParagraph => "Next paragraph",
            Self::PreviousParagraph => "Previous paragraph",
            Self::NextWord => "Next word",
            Self::PreviousWord => "Previous word",
            Self::WordEnd => "End of word",
            Self::FirstParagraph => "First paragraph",
            Self::LastParagraph => "Last paragraph",
            Self::HalfPageDown => "Half page down",
            Self::HalfPageUp => "Half page up",
            Self::LineStart => "Start of line",
            Self::LineEnd => "End of line",
            Self::ZoomIn => "Zoom in",
            Self::ZoomOut => "Zoom out",
            Self::ResetZoom => "Reset zoom",
            Self::PreviousChapter => "Previous chapter",
            Self::NextChapter => "Next chapter",
            Self::ToggleContents => "Toggle Contents sidebar",
            Self::PlayPause => "Play or pause",
            Self::Restart => "Restart from cursor",
            Self::SeekBack => "Seek back",
            Self::SeekForward => "Seek forward",
            Self::ClearCursor => "Clear cursor",
            Self::Slower => "Slow down",
            Self::Faster => "Speed up",
            Self::Theme => "Toggle theme",
            Self::Fullscreen => "Toggle fullscreen",
            Self::Quit => "Quit",
            Self::Help => "Open help guide",
            Self::Snap => "Snap to spoken word",
            Self::ToggleBookmark => "Toggle bookmark",
            Self::Search => "Search document",
            Self::NextMatch => "Next search match",
            Self::PreviousMatch => "Previous search match",
            Self::Copy => "Copy selection",
        }
    }

    pub fn default_binding(self) -> Binding {
        match self {
            Self::Open => Binding::plain(Key::O),
            Self::NextParagraph => Binding::plain(Key::J),
            Self::PreviousParagraph => Binding::plain(Key::K),
            Self::NextWord => Binding::plain(Key::W),
            Self::PreviousWord => Binding::plain(Key::B),
            Self::WordEnd => Binding::plain(Key::E),
            Self::FirstParagraph => Binding::plain(Key::G),
            Self::LastParagraph => Binding::shift(Key::G),
            Self::HalfPageDown => Binding::ctrl(Key::D),
            Self::HalfPageUp => Binding::ctrl(Key::U),
            Self::LineStart => Binding::plain(Key::Num0),
            Self::LineEnd => Binding::shift(Key::Num4),
            Self::ZoomIn => Binding::plain(Key::Plus),
            Self::ZoomOut => Binding::plain(Key::Minus),
            Self::ResetZoom => Binding::ctrl(Key::Num0),
            Self::PreviousChapter => Binding::plain(Key::OpenBracket),
            Self::NextChapter => Binding::plain(Key::CloseBracket),
            Self::ToggleContents => Binding::plain(Key::C),
            Self::PlayPause => Binding::plain(Key::Space),
            Self::Restart => Binding::plain(Key::Enter),
            Self::SeekBack => Binding::plain(Key::H),
            Self::SeekForward => Binding::plain(Key::L),
            Self::ClearCursor => Binding::plain(Key::Escape),
            Self::Slower => Binding::plain(Key::Comma),
            Self::Faster => Binding::plain(Key::Period),
            Self::Theme => Binding::plain(Key::T),
            Self::Fullscreen => Binding::plain(Key::F),
            Self::Quit => Binding::plain(Key::Q),
            Self::Help => Binding::shift(Key::Questionmark),
            Self::Snap => Binding::plain(Key::Z),
            Self::ToggleBookmark => Binding::plain(Key::M),
            Self::Search => Binding::plain(Key::Slash),
            Self::NextMatch => Binding::plain(Key::N),
            Self::PreviousMatch => Binding::shift(Key::N),
            Self::Copy => Binding::ctrl(Key::C),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Binding {
    pub key: Key,
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
}

impl Binding {
    pub fn plain(key: Key) -> Self {
        Self {
            key,
            ctrl: false,
            shift: false,
            alt: false,
        }
    }

    pub fn ctrl(key: Key) -> Self {
        Self {
            key,
            ctrl: true,
            shift: false,
            alt: false,
        }
    }

    pub fn shift(key: Key) -> Self {
        Self {
            key,
            ctrl: false,
            shift: true,
            alt: false,
        }
    }

    pub fn matches(self, context: &egui::Context) -> bool {
        context.input(|input| {
            let ctrl = input.modifiers.ctrl || input.modifiers.command;
            if self.key == Key::Plus {
                return (input.key_pressed(Key::Plus)
                    || (input.key_pressed(Key::Equals) && input.modifiers.shift))
                    && ctrl == self.ctrl
                    && input.modifiers.alt == self.alt;
            }
            input.key_pressed(self.key)
                && ctrl == self.ctrl
                && input.modifiers.shift == self.shift
                && input.modifiers.alt == self.alt
        })
    }

    pub fn label(self) -> String {
        let mut label = String::new();
        if self.ctrl {
            label.push_str("Ctrl+");
        }
        if self.alt {
            label.push_str("Alt+");
        }
        if self.shift {
            label.push_str("Shift+");
        }
        if self.key == Key::Num4 && self.shift && !self.ctrl && !self.alt {
            return "$".to_owned();
        }
        label.push_str(self.key.symbol_or_name());
        label
    }

    pub fn encode(self) -> String {
        let mut value = String::new();
        if self.ctrl {
            value.push_str("Ctrl+");
        }
        if self.alt {
            value.push_str("Alt+");
        }
        if self.shift {
            value.push_str("Shift+");
        }
        value.push_str(self.key.name());
        value
    }

    pub fn parse(value: &str) -> Option<Self> {
        let mut binding = Self::plain(Key::Space);
        let mut key = None;
        for part in value.split('+') {
            match part {
                "Ctrl" => binding.ctrl = true,
                "Alt" => binding.alt = true,
                "Shift" => binding.shift = true,
                _ => key = Key::from_name(part),
            }
        }
        binding.key = key?;
        Some(binding)
    }
}

impl fmt::Display for Binding {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.label())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Keymap {
    bindings: BTreeMap<Action, Binding>,
}

impl Default for Keymap {
    fn default() -> Self {
        let mut keymap = Self {
            bindings: BTreeMap::new(),
        };
        keymap.reset_all();
        keymap
    }
}

impl Keymap {
    pub fn binding(&self, action: Action) -> Binding {
        self.bindings
            .get(&action)
            .copied()
            .unwrap_or_else(|| action.default_binding())
    }

    pub fn entries(&self) -> Vec<(String, String)> {
        self.bindings
            .iter()
            .map(|(action, binding)| (action.id().to_owned(), binding.encode()))
            .collect()
    }

    pub fn from_entries(entries: impl IntoIterator<Item = (String, String)>) -> Self {
        let mut keymap = Self::default();
        for (action, binding) in entries {
            if let Some(action) = Action::from_id(&action)
                && let Some(binding) = Binding::parse(&binding)
            {
                keymap.bindings.insert(action, binding);
            }
        }
        if keymap.binding(Action::ResetZoom) == Binding::plain(Key::Num0) {
            keymap.reset(Action::ResetZoom);
        }
        keymap
    }

    pub fn conflict(&self, action: Action, binding: Binding) -> Option<Action> {
        self.bindings
            .iter()
            .find(|(other, current)| **other != action && **current == binding)
            .map(|(other, _)| *other)
    }

    /// Binds an action. Returns the conflicting action without changing the map.
    pub fn bind(&mut self, action: Action, binding: Binding) -> Result<(), Action> {
        if let Some(conflict) = self.conflict(action, binding) {
            return Err(conflict);
        }
        self.bindings.insert(action, binding);
        Ok(())
    }

    pub fn reset(&mut self, action: Action) {
        self.bindings.insert(action, action.default_binding());
    }

    pub fn reset_all(&mut self) {
        self.bindings = Action::ALL
            .iter()
            .map(|action| (*action, action.default_binding()))
            .collect();
    }

    pub fn pressed(&self, context: &egui::Context) -> Option<Action> {
        Action::ALL
            .iter()
            .copied()
            .find(|action| self.binding(*action).matches(context))
    }

    pub fn action_pressed(&self, context: &egui::Context, action: Action) -> bool {
        self.binding(action).matches(context)
    }
}

/// Captures one key press. Escape cancels capture instead of becoming a binding.
pub fn capture_binding(context: &egui::Context) -> Capture {
    let event = context.input(|input| {
        input.events.iter().find_map(|event| match event {
            egui::Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } => Some((*key, *modifiers)),
            _ => None,
        })
    });
    match event {
        Some((Key::Escape, _)) => Capture::Cancelled,
        Some((key, modifiers)) => Capture::Binding(Binding {
            key,
            ctrl: modifiers.ctrl || modifiers.command,
            shift: modifiers.shift,
            alt: modifiers.alt,
        }),
        None => Capture::Pending,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Capture {
    Pending,
    Cancelled,
    Binding(Binding),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_have_no_conflicts() {
        let keymap = Keymap::default();
        for action in Action::ALL {
            assert_eq!(
                keymap.conflict(*action, keymap.binding(*action)),
                None,
                "{action:?}"
            );
        }
    }

    #[test]
    fn the_contents_sidebar_is_bound_to_c_and_can_be_remapped() {
        let keymap = Keymap::default();
        assert_eq!(
            keymap.binding(Action::ToggleContents),
            Binding::plain(Key::C)
        );

        let remapped = Keymap::from_entries([("toggle_contents".to_owned(), "Ctrl+K".to_owned())]);
        assert_eq!(
            remapped.binding(Action::ToggleContents),
            Binding::ctrl(Key::K)
        );
    }

    #[test]
    fn bare_n_and_shift_n_reach_the_search_actions() {
        let keymap = Keymap::default();
        let ctx = egui::Context::default();

        ctx.begin_pass(egui::RawInput {
            events: vec![egui::Event::Key {
                key: Key::N,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
            ..Default::default()
        });
        assert!(keymap.action_pressed(&ctx, Action::NextMatch));
        assert!(!keymap.action_pressed(&ctx, Action::PreviousMatch));
        let mut output = ctx.end_pass();
        output.textures_delta.clear();

        ctx.begin_pass(egui::RawInput {
            events: vec![
                egui::Event::ModifiersChanged(egui::Modifiers::SHIFT),
                egui::Event::Key {
                    key: Key::N,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::SHIFT,
                },
            ],
            ..Default::default()
        });
        assert!(keymap.action_pressed(&ctx, Action::PreviousMatch));
        assert!(!keymap.action_pressed(&ctx, Action::NextMatch));
        let mut output = ctx.end_pass();
        output.textures_delta.clear();
    }

    #[test]
    fn binding_encoding_round_trips() {
        for action in Action::ALL {
            let binding = action.default_binding();
            assert_eq!(Binding::parse(&binding.encode()), Some(binding));
        }
    }

    #[test]
    fn saved_bindings_override_defaults_and_unknown_rows_are_ignored() {
        let keymap = Keymap::from_entries([
            ("play_pause".to_owned(), "Ctrl+P".to_owned()),
            ("unknown".to_owned(), "X".to_owned()),
            ("theme".to_owned(), "not-a-key".to_owned()),
        ]);

        assert_eq!(keymap.binding(Action::PlayPause), Binding::ctrl(Key::P));
        assert_eq!(keymap.binding(Action::Theme), Binding::plain(Key::T));
    }

    #[test]
    fn line_keys_use_zero_and_dollar_and_reset_zoom_moves_to_ctrl_zero() {
        let keymap = Keymap::default();

        assert_eq!(keymap.binding(Action::LineStart), Binding::plain(Key::Num0));
        assert_eq!(keymap.binding(Action::LineEnd), Binding::shift(Key::Num4));
        assert_eq!(keymap.binding(Action::ResetZoom), Binding::ctrl(Key::Num0));
        assert_eq!(keymap.binding(Action::LineEnd).label(), "$");
    }

    #[test]
    fn an_old_zero_reset_zoom_binding_migrates() {
        let keymap = Keymap::from_entries([("reset_zoom".to_owned(), "Num0".to_owned())]);

        assert_eq!(keymap.binding(Action::ResetZoom), Binding::ctrl(Key::Num0));
        assert_eq!(keymap.binding(Action::LineStart), Binding::plain(Key::Num0));
    }

    #[test]
    fn conflicts_are_rejected_without_changing_the_binding() {
        let mut keymap = Keymap::default();
        let error = keymap
            .bind(Action::Theme, Binding::plain(Key::J))
            .unwrap_err();

        assert_eq!(error, Action::NextParagraph);
        assert_eq!(keymap.binding(Action::Theme), Binding::plain(Key::T));
    }

    #[test]
    fn reset_restores_one_or_every_default() {
        let mut keymap = Keymap::default();
        keymap.bind(Action::Theme, Binding::ctrl(Key::Y)).unwrap();
        keymap.reset(Action::Theme);
        assert_eq!(keymap.binding(Action::Theme), Binding::plain(Key::T));

        keymap.bind(Action::Theme, Binding::ctrl(Key::Y)).unwrap();
        keymap.reset_all();
        assert_eq!(keymap.binding(Action::Theme), Binding::plain(Key::T));
    }
}
