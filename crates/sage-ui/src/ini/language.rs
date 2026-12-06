//! `Language` block from `Language.ini`.
//!
//! Ported from: `Core/GameEngine/Source/GameClient/GlobalLanguage.cpp`
//! (`GlobalLanguage::parseGlobalLanguageDefinition`).

sage_ini::ini_block! {
    /// Global localization and font settings.
    pub struct GlobalLanguage : "Language" {
        /// Font used for non-Western character sets.
        "UnicodeFontName" => unicode_font_name: String, text = String::new();
        /// Local font file installed into the user data directory.
        "LocalFontFile" => local_font_file: String, text = String::new();
        /// Extra font size adjustment applied at high resolution, in points.
        "ResolutionFontAdjustment" => resolution_font_adjustment: f32, decimal(0.0, 100.0) = 0.0;
        /// Font sizing strategy (`CLASSIC`, `STRICT`, or `BALANCED`).
        ///
        /// Upstream resolves this through `ResolutionFontSizeMethodNames`; the symbolic value is
        /// kept as text until the localization manager lands with Phase 3.1.
        "ResolutionFontSizeMethod" => resolution_font_size_method: String, text = String::new();
        /// Walk speed of military captions in characters per frame.
        "MilitaryCaptionSpeed" => military_caption_speed: i32, integer(0, 1000) = 0;
        /// Whether captions wrap on hard word boundaries.
        "UseHardWordWrap" => use_hard_word_wrap: bool, boolean = false;
    }
}
