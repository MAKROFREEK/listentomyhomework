use std::fmt;

/// The default eight-voice Kokoro blend. The exact string is part of every
/// audio cache key, so it must stay stable.
pub const DEFAULT_VOICE_BLEND: &str = "af_alloy(0.13)+af_heart(0.13)+af_sarah(0.13)+am_eric(0.13)+am_fenrir(0.13)+am_liam(0.13)+am_michael(0.13)+am_onyx(0.13)";

pub const AVAILABLE_VOICES: [&str; 8] = [
    "af_alloy",
    "af_heart",
    "af_sarah",
    "am_eric",
    "am_fenrir",
    "am_liam",
    "am_michael",
    "am_onyx",
];

#[derive(Debug, Clone, PartialEq)]
pub struct VoiceComponent {
    pub name: String,
    /// Weight normalized so the components sum to 1.0.
    pub weight: f32,
}

/// A single voice or a weighted blend, parsed from the voice string in the
/// cache key.
#[derive(Debug, Clone, PartialEq)]
pub struct VoiceMix {
    components: Vec<VoiceComponent>,
}

impl VoiceMix {
    pub fn parse(spec: &str) -> Result<Self, VoiceError> {
        let spec = spec.trim();
        if spec.is_empty() {
            return Err(VoiceError::Empty);
        }

        let mut components = Vec::new();
        for part in spec.split('+') {
            let part = part.trim();
            if part.is_empty() {
                return Err(VoiceError::EmptyComponent);
            }

            let (name, weight) = match part.split_once('(') {
                Some((name, rest)) => {
                    let weight = rest.strip_suffix(')').ok_or(VoiceError::MalformedWeight)?;
                    let weight = weight
                        .trim()
                        .parse::<f32>()
                        .map_err(|_| VoiceError::InvalidWeight(weight.trim().to_owned()))?;
                    (name.trim(), weight)
                }
                None => (part, 1.0),
            };

            if !valid_name(name) {
                return Err(VoiceError::InvalidName(name.to_owned()));
            }
            if !weight.is_finite() || weight <= 0.0 {
                return Err(VoiceError::InvalidWeight(weight.to_string()));
            }

            components.push(VoiceComponent {
                name: name.to_owned(),
                weight,
            });
        }

        let total: f32 = components.iter().map(|component| component.weight).sum();
        if !total.is_finite() || total <= 0.0 {
            return Err(VoiceError::InvalidWeight(total.to_string()));
        }
        for component in &mut components {
            component.weight /= total;
        }

        Ok(Self { components })
    }

    pub fn components(&self) -> &[VoiceComponent] {
        &self.components
    }
}

fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '_' | '-'))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VoiceError {
    Empty,
    EmptyComponent,
    InvalidName(String),
    InvalidWeight(String),
    MalformedWeight,
}

impl fmt::Display for VoiceError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => formatter.write_str("the voice string is empty"),
            Self::EmptyComponent => formatter.write_str("the voice string has an empty component"),
            Self::InvalidName(name) => write!(formatter, "invalid voice name \"{name}\""),
            Self::InvalidWeight(weight) => {
                write!(formatter, "invalid voice weight \"{weight}\"")
            }
            Self::MalformedWeight => {
                formatter.write_str("a voice weight must be written as name(weight)")
            }
        }
    }
}

impl std::error::Error for VoiceError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_blend_has_all_eight_normalized_voices() {
        let mix = VoiceMix::parse(DEFAULT_VOICE_BLEND).unwrap();

        assert_eq!(mix.components().len(), AVAILABLE_VOICES.len());
        for (component, name) in mix.components().iter().zip(AVAILABLE_VOICES) {
            assert_eq!(component.name, name);
            assert!((component.weight - 0.125).abs() < 1e-6);
        }
    }

    #[test]
    fn a_single_voice_is_a_full_weight_override() {
        let mix = VoiceMix::parse("af_heart").unwrap();

        assert_eq!(
            mix.components(),
            [VoiceComponent {
                name: "af_heart".to_owned(),
                weight: 1.0,
            }]
        );
    }

    #[test]
    fn explicit_weights_are_normalized() {
        let mix = VoiceMix::parse("af_heart(1)+am_onyx(3)").unwrap();

        assert_eq!(mix.components().len(), 2);
        assert!((mix.components()[0].weight - 0.25).abs() < 1e-6);
        assert!((mix.components()[1].weight - 0.75).abs() < 1e-6);
    }

    #[test]
    fn invalid_voice_strings_are_rejected() {
        assert_eq!(VoiceMix::parse(""), Err(VoiceError::Empty));
        assert_eq!(
            VoiceMix::parse("af_heart+"),
            Err(VoiceError::EmptyComponent)
        );
        assert!(matches!(
            VoiceMix::parse("af_heart(0)"),
            Err(VoiceError::InvalidWeight(_))
        ));
        assert!(matches!(
            VoiceMix::parse("af_heart(nope)"),
            Err(VoiceError::InvalidWeight(_))
        ));
        assert_eq!(
            VoiceMix::parse("af_heart(0.5"),
            Err(VoiceError::MalformedWeight)
        );
        assert!(matches!(
            VoiceMix::parse("af heart"),
            Err(VoiceError::InvalidName(_))
        ));
    }
}
