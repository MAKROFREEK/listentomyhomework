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

    /// Theme-aware compositing. The stored colour is never rewritten; on a
    /// dark page the same hue is darkened so text painted over the band stays
    /// readable instead of washing out under a pale block.
    pub fn color32_for_page(self, opacity: f32, dark: bool, darkening: f32) -> egui::Color32 {
        if !dark {
            return self.color32(opacity);
        }
        let scale = |channel: u8| (channel as f32 * darkening).round() as u8;
        let alpha = (opacity.clamp(0.0, 1.0) * 255.0).round() as u8;
        egui::Color32::from_rgba_unmultiplied(scale(self.r), scale(self.g), scale(self.b), alpha)
    }
}

/// One swatch in the highlight palette. Every swatch fixes a hue; the three
/// overlay layers keep their own saturation and lightness so choosing a colour
/// moves all three together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HighlightPalette {
    Pink,
    Red,
    Orange,
    Yellow,
    Lime,
    Green,
    Blue,
    Indigo,
    Purple,
    Gray,
}

impl HighlightPalette {
    pub const ALL: [Self; 10] = [
        Self::Pink,
        Self::Red,
        Self::Orange,
        Self::Yellow,
        Self::Lime,
        Self::Green,
        Self::Blue,
        Self::Indigo,
        Self::Purple,
        Self::Gray,
    ];

    const PARAGRAPH: (f32, f32) = (0.35, 0.80);
    const WORD: (f32, f32) = (0.50, 0.67);
    const CURSOR: (f32, f32) = (0.85, 0.58);

    pub fn name(self) -> &'static str {
        match self {
            Self::Pink => "Pink",
            Self::Red => "Red",
            Self::Orange => "Orange",
            Self::Yellow => "Yellow",
            Self::Lime => "Lime",
            Self::Green => "Green",
            Self::Blue => "Blue",
            Self::Indigo => "Indigo",
            Self::Purple => "Purple",
            Self::Gray => "Gray",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Pink => "pink",
            Self::Red => "red",
            Self::Orange => "orange",
            Self::Yellow => "yellow",
            Self::Lime => "lime",
            Self::Green => "green",
            Self::Blue => "blue",
            Self::Indigo => "indigo",
            Self::Purple => "purple",
            Self::Gray => "gray",
        }
    }

    pub fn from_key(value: &str) -> Option<Self> {
        let value = value.trim();
        Self::ALL
            .into_iter()
            .find(|palette| palette.key().eq_ignore_ascii_case(value))
    }

    fn hue(self) -> Option<f32> {
        match self {
            Self::Pink => Some(330.0),
            Self::Red => Some(0.0),
            Self::Orange => Some(28.0),
            Self::Yellow => Some(52.0),
            Self::Lime => Some(85.0),
            Self::Green => Some(140.0),
            Self::Blue => Some(217.0),
            Self::Indigo => Some(255.0),
            Self::Purple => Some(288.0),
            Self::Gray => None,
        }
    }

    pub fn paragraph(self) -> Rgb {
        self.layer(Self::PARAGRAPH)
    }

    pub fn word(self) -> Rgb {
        self.layer(Self::WORD)
    }

    pub fn cursor(self) -> Rgb {
        self.layer(Self::CURSOR)
    }

    fn layer(self, (saturation, lightness): (f32, f32)) -> Rgb {
        let saturation = if self.hue().is_some() {
            saturation
        } else {
            0.0
        };
        hsl_to_rgb(self.hue().unwrap_or(0.0), saturation, lightness)
    }

    /// Nearest palette swatch for a legacy custom colour. Near-neutral colours
    /// become gray; otherwise the closest hue wins.
    pub fn nearest(color: Rgb) -> Self {
        let (hue, saturation, _) = rgb_to_hsl(color);
        if saturation < 0.12 {
            return Self::Gray;
        }
        Self::ALL
            .into_iter()
            .filter_map(|palette| {
                palette
                    .hue()
                    .map(|candidate| (palette, hue_distance(hue, candidate)))
            })
            .min_by(|left, right| left.1.total_cmp(&right.1))
            .map_or(Self::Blue, |(palette, _)| palette)
    }
}

fn hue_distance(left: f32, right: f32) -> f32 {
    let distance = (left - right).abs() % 360.0;
    distance.min(360.0 - distance)
}

fn hsl_to_rgb(hue: f32, saturation: f32, lightness: f32) -> Rgb {
    let hue = (hue.rem_euclid(360.0)) / 60.0;
    let chroma = (1.0 - (2.0 * lightness - 1.0).abs()) * saturation;
    let second = chroma * (1.0 - (hue % 2.0 - 1.0).abs());
    let base = lightness - chroma / 2.0;
    let (red, green, blue) = match hue as u32 {
        0 => (chroma, second, 0.0),
        1 => (second, chroma, 0.0),
        2 => (0.0, chroma, second),
        3 => (0.0, second, chroma),
        4 => (second, 0.0, chroma),
        _ => (chroma, 0.0, second),
    };
    let channel = |value: f32| ((value + base) * 255.0).round().clamp(0.0, 255.0) as u8;
    Rgb::new(channel(red), channel(green), channel(blue))
}

fn rgb_to_hsl(color: Rgb) -> (f32, f32, f32) {
    let red = f32::from(color.r) / 255.0;
    let green = f32::from(color.g) / 255.0;
    let blue = f32::from(color.b) / 255.0;
    let maximum = red.max(green).max(blue);
    let minimum = red.min(green).min(blue);
    let lightness = (maximum + minimum) / 2.0;
    let delta = maximum - minimum;
    if delta == 0.0 {
        return (0.0, 0.0, lightness);
    }
    let saturation = delta / (1.0 - (2.0 * lightness - 1.0).abs());
    let hue = if maximum == red {
        ((green - blue) / delta).rem_euclid(6.0)
    } else if maximum == green {
        (blue - red) / delta + 2.0
    } else {
        (red - green) / delta + 4.0
    };
    (hue * 60.0, saturation, lightness)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HighlightSettings {
    pub palette: HighlightPalette,
    pub opacity: f32,
}

impl Default for HighlightSettings {
    fn default() -> Self {
        Self {
            palette: HighlightPalette::Blue,
            opacity: 1.0,
        }
    }
}

impl HighlightSettings {
    pub const PALETTE_KEY: &'static str = "highlight.palette";
    pub const PARAGRAPH_KEY: &'static str = "highlight.paragraph";
    pub const WORD_KEY: &'static str = "highlight.word";
    pub const CURSOR_KEY: &'static str = "highlight.cursor";
    pub const OPACITY_KEY: &'static str = "highlight.opacity";

    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Loads the saved palette and opacity. Legacy per-layer colours migrate
    /// once to the nearest palette swatch using the cursor colour hue.
    pub fn from_entries(entries: &[(String, String)]) -> Self {
        let mut palette = None;
        let mut paragraph = None;
        let mut word = None;
        let mut cursor = None;
        let mut opacity = 1.0;
        for (key, value) in entries {
            match key.as_str() {
                Self::PALETTE_KEY => {
                    if let Some(parsed) = HighlightPalette::from_key(value) {
                        palette = Some(parsed);
                    }
                }
                Self::PARAGRAPH_KEY => paragraph = Rgb::parse(value),
                Self::WORD_KEY => word = Rgb::parse(value),
                Self::CURSOR_KEY => cursor = Rgb::parse(value),
                Self::OPACITY_KEY => {
                    if let Ok(parsed) = value.parse::<f32>()
                        && (0.05..=1.0).contains(&parsed)
                    {
                        opacity = parsed;
                    }
                }
                _ => {}
            }
        }
        if let Some(palette) = palette {
            return Self { palette, opacity };
        }
        let old_blue_defaults = paragraph == Some(Rgb::new(0x5a, 0xa0, 0xff))
            && word == Some(Rgb::new(0x2d, 0x73, 0xeb))
            && cursor == Some(Rgb::new(0x7f, 0xb2, 0xff));
        if old_blue_defaults && (opacity - 0.43).abs() < 1e-6 {
            return Self::default();
        }
        let palette = cursor.map_or(HighlightPalette::Blue, HighlightPalette::nearest);
        Self { palette, opacity }
    }

    pub fn entries(self) -> [(String, String); 2] {
        [
            (Self::PALETTE_KEY.to_owned(), self.palette.key().to_owned()),
            (Self::OPACITY_KEY.to_owned(), format!("{:.2}", self.opacity)),
        ]
    }

    pub fn paragraph(self) -> Rgb {
        self.palette.paragraph()
    }

    pub fn word(self) -> Rgb {
        self.palette.word()
    }

    pub fn cursor(self) -> Rgb {
        self.palette.cursor()
    }

    pub fn paragraph_color(self) -> egui::Color32 {
        self.paragraph().color32(self.opacity)
    }

    pub fn word_color(self) -> egui::Color32 {
        self.word().color32(self.opacity)
    }

    pub fn cursor_color(self) -> egui::Color32 {
        self.cursor().color32(self.opacity)
    }

    pub fn paragraph_color_for(self, dark: bool) -> egui::Color32 {
        self.paragraph().color32_for_page(self.opacity, dark, 0.40)
    }

    pub fn word_color_for(self, dark: bool) -> egui::Color32 {
        self.word().color32_for_page(self.opacity, dark, 0.50)
    }

    pub fn cursor_color_for(self, dark: bool) -> egui::Color32 {
        self.cursor().color32_for_page(self.opacity, dark, 0.60)
    }

    /// PDF text lives inside the raster image, so a highlight paints on top of
    /// it. These bands use a fraction of the stored opacity so the source text
    /// stays readable; the stored colours and opacity are not rewritten.
    pub fn pdf_paragraph_color(self, dark: bool) -> egui::Color32 {
        self.paragraph()
            .color32_for_page(self.opacity * 0.20, dark, 0.40)
    }

    pub fn pdf_word_color(self, dark: bool) -> egui::Color32 {
        self.word()
            .color32_for_page(self.opacity * 0.40, dark, 0.50)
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
    fn palette_names_keys_and_order_are_stable() {
        let names: Vec<&str> = HighlightPalette::ALL
            .into_iter()
            .map(HighlightPalette::name)
            .collect();
        assert_eq!(
            names,
            vec![
                "Pink", "Red", "Orange", "Yellow", "Lime", "Green", "Blue", "Indigo", "Purple",
                "Gray",
            ]
        );
        for palette in HighlightPalette::ALL {
            assert_eq!(
                HighlightPalette::from_key(palette.key()),
                Some(palette),
                "{} did not round trip",
                palette.name()
            );
        }
    }

    #[test]
    fn saved_values_override_the_defaults_and_round_trip() {
        let settings = HighlightSettings {
            palette: HighlightPalette::Green,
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
                HighlightSettings::PALETTE_KEY.to_owned(),
                "not-a-colour".to_owned(),
            ),
            (
                HighlightSettings::PARAGRAPH_KEY.to_owned(),
                "nope".to_owned(),
            ),
            (HighlightSettings::OPACITY_KEY.to_owned(), "3.0".to_owned()),
        ]);

        assert_eq!(settings, HighlightSettings::default());
    }

    #[test]
    fn legacy_blue_defaults_migrate_to_blue() {
        let settings = HighlightSettings::from_entries(&[
            (
                HighlightSettings::PARAGRAPH_KEY.to_owned(),
                "#5aa0ff".to_owned(),
            ),
            (HighlightSettings::WORD_KEY.to_owned(), "#2d73eb".to_owned()),
            (
                HighlightSettings::CURSOR_KEY.to_owned(),
                "#7fb2ff".to_owned(),
            ),
            (HighlightSettings::OPACITY_KEY.to_owned(), "0.43".to_owned()),
        ]);

        assert_eq!(settings, HighlightSettings::default());
    }

    #[test]
    fn legacy_custom_colours_migrate_by_cursor_hue() {
        let settings = HighlightSettings::from_entries(&[
            (
                HighlightSettings::PARAGRAPH_KEY.to_owned(),
                "#5aa0ff".to_owned(),
            ),
            (HighlightSettings::WORD_KEY.to_owned(), "#2d73eb".to_owned()),
            (
                HighlightSettings::CURSOR_KEY.to_owned(),
                "#7fb2ff".to_owned(),
            ),
            (HighlightSettings::OPACITY_KEY.to_owned(), "0.5".to_owned()),
        ]);

        assert_eq!(settings.palette, HighlightPalette::Blue);
        assert_eq!(settings.opacity, 0.5);

        let green = HighlightSettings::from_entries(&[(
            HighlightSettings::CURSOR_KEY.to_owned(),
            "#22dd44".to_owned(),
        )]);
        assert_eq!(green.palette, HighlightPalette::Green);

        let neutral = HighlightSettings::from_entries(&[(
            HighlightSettings::CURSOR_KEY.to_owned(),
            "#808080".to_owned(),
        )]);
        assert_eq!(neutral.palette, HighlightPalette::Gray);
    }

    #[test]
    fn reset_restores_blue_and_full_opacity() {
        let mut settings = HighlightSettings {
            palette: HighlightPalette::Purple,
            opacity: 0.5,
        };

        settings.reset();

        assert_eq!(settings, HighlightSettings::default());
        assert_eq!(settings.paragraph(), HighlightPalette::Blue.paragraph());
        assert_eq!(settings.word(), HighlightPalette::Blue.word());
        assert_eq!(settings.cursor(), HighlightPalette::Blue.cursor());
        assert_eq!(settings.opacity, 1.0);
    }

    #[test]
    fn layers_share_the_swatch_hue_but_keep_their_own_tone() {
        let pink = HighlightSettings {
            palette: HighlightPalette::Pink,
            ..HighlightSettings::default()
        };
        let (paragraph_hue, _, _) = rgb_to_hsl(pink.paragraph());
        let (word_hue, _, _) = rgb_to_hsl(pink.word());
        let (cursor_hue, _, _) = rgb_to_hsl(pink.cursor());
        assert!((paragraph_hue - 330.0).abs() < 1.0);
        assert!((word_hue - 330.0).abs() < 1.0);
        assert!((cursor_hue - 330.0).abs() < 1.0);

        let gray = HighlightPalette::Gray;
        assert_eq!(gray.paragraph(), Rgb::new(0xcc, 0xcc, 0xcc));
        let (_, saturation, _) = rgb_to_hsl(gray.cursor());
        assert_eq!(saturation, 0.0);
    }

    #[test]
    fn every_swatch_keeps_text_readable_in_both_themes() {
        let light_text = Rgb::new(0x20, 0x20, 0x20);
        let dark_text = Rgb::new(0xe8, 0xe3, 0xd9);
        for palette in HighlightPalette::ALL {
            let settings = HighlightSettings {
                palette,
                ..HighlightSettings::default()
            };
            for (layer, color) in [
                ("paragraph", settings.paragraph()),
                ("word", settings.word()),
            ] {
                let light_contrast = contrast(light_text, color);
                assert!(
                    light_contrast >= 4.5,
                    "{} {layer} light contrast {light_contrast:.2}",
                    palette.name()
                );
                let dark_rgb = match layer {
                    "paragraph" => settings.paragraph_color_for(true),
                    _ => settings.word_color_for(true),
                };
                let dark_contrast = contrast(
                    dark_text,
                    Rgb::new(dark_rgb.r(), dark_rgb.g(), dark_rgb.b()),
                );
                assert!(
                    dark_contrast >= 4.5,
                    "{} {layer} dark contrast {dark_contrast:.2}",
                    palette.name()
                );
            }
        }
    }

    #[test]
    fn pdf_highlights_leave_raster_text_readable() {
        let settings = HighlightSettings::default();
        let paragraph = settings.pdf_paragraph_color(false);
        let word = settings.pdf_word_color(false);

        assert!(paragraph.a() < word.a());
        assert!(word.a() < 255);
        assert_eq!(settings, HighlightSettings::default());
    }

    #[test]
    fn dark_pages_darken_the_same_stored_colours() {
        let settings = HighlightSettings::default();
        let light = settings.paragraph_color_for(false);
        let dark = settings.paragraph_color_for(true);

        assert_eq!(light, settings.paragraph_color());
        assert!(dark.r() < light.r());
        assert_eq!(settings, HighlightSettings::default());
        assert_ne!(settings.paragraph(), settings.word());
    }

    #[test]
    fn opacity_feeds_every_layer_alpha() {
        let settings = HighlightSettings {
            opacity: 0.5,
            ..HighlightSettings::default()
        };

        assert_eq!(settings.word_color().a(), 128);
        assert_eq!(settings.cursor_color().a(), 128);
        assert_eq!(settings.paragraph_color().a(), 128);
    }

    fn relative_luminance(color: Rgb) -> f32 {
        let channel = |value: u8| {
            let value = f32::from(value) / 255.0;
            if value <= 0.04045 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(color.r) + 0.7152 * channel(color.g) + 0.0722 * channel(color.b)
    }

    fn contrast(left: Rgb, right: Rgb) -> f32 {
        let left = relative_luminance(left);
        let right = relative_luminance(right);
        let (lighter, darker) = if left > right {
            (left, right)
        } else {
            (right, left)
        };
        (lighter + 0.05) / (darker + 0.05)
    }
}
