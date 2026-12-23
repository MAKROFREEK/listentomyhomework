//! Version and license metadata shown by the About screen.
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const MODEL_NAME: &str = "Kokoro-82M (OpenReader ONNX export)";
pub const MODEL_SOURCE: &str = "richardr1126/Kokoro-82M-OpenReader";

/// ONNX Runtime binary linked through `ort` 2.0.0-rc.15. Keep this in step
/// with the `ort` build configuration and `THIRD_PARTY_NOTICES.md`.
pub const ONNX_RUNTIME_VERSION: &str = "1.31.0";
pub const ORT_VERSION: &str = "2.0.0-rc.15";

/// Prebuilt runtime installed by `scripts/install-pdfium.sh`.
pub const PDFIUM_VERSION: &str = "158.0.8125.0";
pub const PDFIUM_RELEASE: &str = "chromium/8125";
pub const PDFIUM_LICENSE: &str = "BSD-3-Clause";
pub const PDFIUM_LICENSE_URL: &str =
    "https://pdfium.googlesource.com/pdfium/+/refs/heads/main/LICENSE";

pub const APPLICATION_LICENSE: &str = include_str!("../LICENSE");
pub const THIRD_PARTY_NOTICES: &str = include_str!("../THIRD_PARTY_NOTICES.md");

pub fn model_digest() -> &'static str {
    crate::model_assets::MODEL.sha256
}

pub fn model_digest_short() -> String {
    format!("{}…", &model_digest()[..12])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_version_comes_from_the_crate() {
        assert_eq!(APP_VERSION, env!("CARGO_PKG_VERSION"));
        assert!(!APP_VERSION.is_empty());
    }

    #[test]
    fn application_license_is_embedded() {
        assert!(APPLICATION_LICENSE.contains("GNU GENERAL PUBLIC LICENSE"));
    }

    #[test]
    fn third_party_notices_cover_model_and_runtimes() {
        assert!(THIRD_PARTY_NOTICES.contains("Third-Party Notices"));
        assert!(THIRD_PARTY_NOTICES.contains("Kokoro-82M"));
        assert!(THIRD_PARTY_NOTICES.contains("ONNX Runtime"));
        assert!(THIRD_PARTY_NOTICES.contains("PDFium"));
        assert!(THIRD_PARTY_NOTICES.contains("espeak-ng"));
    }

    #[test]
    fn model_digest_is_the_pinned_model_asset() {
        assert_eq!(model_digest(), crate::model_assets::MODEL.sha256);
        assert_eq!(model_digest().len(), 64);
    }
}
