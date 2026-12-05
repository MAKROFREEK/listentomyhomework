//! User-configurable highlight colours and opacity.

use eframe::egui;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    pub fn parse(value: &str) -> Option<Self> {
        let value = value.trim().trim_start_matches('#');
        if value.len() != 6 {
            return None;
        }
        let r = u8::from_str_radix(&value[0..2], 16).ok()?;
        let g = u8::from_str_radix(&value[2..4], 16).ok()?;
        let b = u8::from_str_radix(&value[4..6], 16).ok()?;
        Some(Self::new(r, g, b))
    }

    pub fn encode(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }

    pub fn color32(self, opacity: f32) -> egui::Color32 {
        let alpha = (opacity.clamp(0.0, 1.0) * 255.0).round() as u8;
        egui::Color32::from_rgba_unmultiplied(self.r, self.g, self.b, alpha)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HighlightSettings {
    pub paragraph: Rgb,
    pub word: Rgb,
    pub cursor: Rgb,
    pub opacity: f32,
}

impl Default for HighlightSettings {
    fn default() -> Self {
        Self {
            paragraph: Rgb::new(90, 160, 255),
            word: Rgb::new(45, 115, 235),
            cursor: Rgb::new(127, 178, 255),
            opacity: 0.43,
        }
    }
}

impl HighlightSettings {
    pub const PARAGRAPH_KEY: &'static str = "highlight.paragraph";
    pub const WORD_KEY: &'static str = "highlight.word";
    pub const CURSOR_KEY: &'static str = "highlight.cursor";
    pub const OPACITY_KEY: &'static str = "highlight.opacity";

    /// Loads saved values, keeping the default for missing or malformed rows.
    pub fn from_entries(entries: &[(String, String)]) -> Self {
        let mut settings = Self::default();
        for (key, value) in entries {
            match key.as_str() {
                Self::PARAGRAPH_KEY => {
                    if let Some(color) = Rgb::parse(value) {
                        settings.paragraph = color;
                    }
                }
                Self::WORD_KEY => {
                    if let Some(color) = Rgb::parse(value) {
                        settings.word = color;
                    }
                }
                Self::CURSOR_KEY => {
                    if let Some(color) = Rgb::parse(value) {
                        settings.cursor = color;
                    }
                }
                Self::OPACITY_KEY => {
                    if let Ok(opacity) = value.parse::<f32>()
                        && (0.05..=1.0).contains(&opacity)
                    {
                        settings.opacity = opacity;
                    }
                }
                _ => {}
            }
        }
        settings
    }

    pub fn entries(self) -> [(String, String); 4] {
        [
            (Self::PARAGRAPH_KEY.to_owned(), self.paragraph.encode()),
            (Self::WORD_KEY.to_owned(), self.word.encode()),
            (Self::CURSOR_KEY.to_owned(), self.cursor.encode()),
            (Self::OPACITY_KEY.to_owned(), format!("{:.2}", self.opacity)),
        ]
    }

    pub fn paragraph_color(self) -> egui::Color32 {
        self.paragraph.color32(self.opacity * 0.45)
    }

    pub fn word_color(self) -> egui::Color32 {
        self.word.color32(self.opacity)
    }

    pub fn cursor_color(self) -> egui::Color32 {
        self.cursor.color32(self.opacity)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_parse_and_encode_as_hex() {
        assert_eq!(Rgb::parse("#2d73eb"), Some(Rgb::new(45, 115, 235)));
        assert_eq!(Rgb::parse("2d73eb"), Some(Rgb::new(45, 115, 235)));
        assert_eq!(Rgb::new(45, 115, 235).encode(), "#2d73eb");
        assert_eq!(Rgb::parse("#12345"), None);
        assert_eq!(Rgb::parse("#zzzzzz"), None);
    }

    #[test]
    fn saved_values_override_the_defaults_and_round_trip() {
        let settings = HighlightSettings {
            paragraph: Rgb::new(1, 2, 3),
            word: Rgb::new(4, 5, 6),
            cursor: Rgb::new(7, 8, 9),
            opacity: 0.75,
        };

        assert_eq!(
            HighlightSettings::from_entries(&settings.entries()),
            settings
        );
    }

    #[test]
    fn malformed_rows_keep_the_defaults() {
        let settings = HighlightSettings::from_entries(&[
            (
                HighlightSettings::PARAGRAPH_KEY.to_owned(),
                "nope".to_owned(),
            ),
            (HighlightSettings::WORD_KEY.to_owned(), "#ffffff".to_owned()),
            (HighlightSettings::OPACITY_KEY.to_owned(), "3.0".to_owned()),
        ]);

        assert_eq!(settings.paragraph, HighlightSettings::default().paragraph);
        assert_eq!(settings.word, Rgb::new(255, 255, 255));
        assert_eq!(settings.opacity, HighlightSettings::default().opacity);
    }

    #[test]
    fn opacity_feeds_every_layer_alpha() {
        let settings = HighlightSettings {
            opacity: 0.5,
            ..HighlightSettings::default()
        };

        assert_eq!(settings.word_color().a(), 128);
        assert_eq!(settings.cursor_color().a(), 128);
        assert!(settings.paragraph_color().a() < settings.word_color().a());
    }
}
