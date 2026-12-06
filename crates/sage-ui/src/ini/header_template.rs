//! `HeaderTemplate` blocks: font settings shared by window headers.
//!
//! Ported from: `Core/GameEngine/Source/GameClient/GUI/HeaderTemplate.cpp`
//! (`HeaderTemplateManager::m_headerFieldParseTable`, `INI::parseHeaderTemplateDefinition`).

sage_ini::ini_block! {
    /// One header font template.
    pub struct HeaderTemplateDefinition : "HeaderTemplate" {
        /// Font family name (`Font`, a quoted string upstream).
        "Font" => font: String, text = String::new();
        /// Point size (`Point`).
        "Point" => point: i32, integer = 0;
        /// Whether the font is bold (`Bold`).
        "Bold" => bold: bool, boolean = false;
    }
}
