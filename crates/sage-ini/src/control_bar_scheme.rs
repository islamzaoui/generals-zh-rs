//! Typed selection data for upstream `ControlBarScheme` INI blocks.
//!
//! Ported from `ControlBarSchemeManager::setControlBarSchemeByPlayerTemplate` and
//! `ControlBarScheme::init` in the pinned upstream `GameClient` implementation. Image-part and
//! animation sub-blocks remain in their parsed fields until their rendering consumers are ported.

use crate::{IniDocument, IniError, IniValue, ParsedField, ParsedIniBlock, SchemaRegistry};

/// Control-bar artwork and dimensions selected for a player side.
#[derive(Debug, Clone, PartialEq)]
pub struct ControlBarSchemeDefinition {
    /// Name following the `ControlBarScheme` block token.
    pub name: String,
    /// Player side matched by the scheme (for example, `America` or `Observer`).
    pub side: String,
    /// Authored layout resolution, in logical pixels.
    pub screen_creation_resolution: Option<[f64; 2]>,
    /// Mapped image name used by the `ControlBarArrow` transition.
    pub gen_arrow: Option<String>,
    /// Remaining scheme fields retained for later rendering ports.
    pub additional_fields: Vec<ParsedField>,
    /// Source file containing this scheme.
    pub source: String,
    /// 1-based block declaration line.
    pub line: usize,
}

/// Failure while projecting a parsed INI block into a `ControlBarScheme` model.
#[derive(Debug, thiserror::Error)]
pub enum ControlBarSchemeError {
    /// The parsed block is not a `ControlBarScheme`.
    #[error("expected ControlBarScheme block, got '{0}'")]
    WrongBlock(String),
    /// A scheme block requires a name.
    #[error("ControlBarScheme block at {path}:{line} has no name")]
    MissingName {
        /// Source file path.
        path: String,
        /// 1-based block declaration line.
        line: usize,
    },
    /// A typed field has a value shape different from its schema.
    #[error("invalid {field} field in ControlBarScheme at {path}:{line}")]
    InvalidField {
        /// Field token.
        field: &'static str,
        /// Source file path.
        path: String,
        /// 1-based field line.
        line: usize,
    },
    /// The authored resolution must contain two finite positive dimensions.
    #[error("invalid ScreenCreationRes in ControlBarScheme at {path}:{line}")]
    InvalidResolution {
        /// Source file path.
        path: String,
        /// 1-based field line.
        line: usize,
    },
    /// The INI document could not be parsed through the registered schema.
    #[error(transparent)]
    Ini(#[from] IniError),
}

impl ControlBarSchemeDefinition {
    /// Projects one parsed block into the selection and arrow-image fields.
    ///
    /// All other scheme values are preserved in `additional_fields` so downstream UI code can
    /// progressively port image parts, animations, queue art, and tab configuration.
    ///
    /// # Errors
    ///
    /// Returns an error for the wrong block type, missing name, or malformed typed fields.
    pub fn from_parsed_block(block: &ParsedIniBlock) -> Result<Self, ControlBarSchemeError> {
        if block.kind != "ControlBarScheme" {
            return Err(ControlBarSchemeError::WrongBlock(block.kind.clone()));
        }
        let name = block
            .name
            .clone()
            .ok_or_else(|| ControlBarSchemeError::MissingName {
                path: block.source.clone(),
                line: block.line,
            })?;
        let mut side = String::new();
        let mut screen_creation_resolution = None;
        let mut gen_arrow = None;
        let mut additional_fields = Vec::new();

        for field in &block.fields {
            match field.name.as_str() {
                "Side" => match &field.value {
                    IniValue::Text(value) => side.clone_from(value),
                    _ => {
                        return Err(ControlBarSchemeError::InvalidField {
                            field: "Side",
                            path: block.source.clone(),
                            line: field.line,
                        });
                    }
                },
                "ScreenCreationRes" => match &field.value {
                    IniValue::Coord2(value)
                        if value
                            .iter()
                            .all(|dimension| dimension.is_finite() && *dimension > 0.0) =>
                    {
                        screen_creation_resolution = Some(*value);
                    }
                    _ => {
                        return Err(ControlBarSchemeError::InvalidResolution {
                            path: block.source.clone(),
                            line: field.line,
                        });
                    }
                },
                "GenArrow" => match &field.value {
                    IniValue::Text(value) => gen_arrow = Some(value.clone()),
                    _ => {
                        return Err(ControlBarSchemeError::InvalidField {
                            field: "GenArrow",
                            path: block.source.clone(),
                            line: field.line,
                        });
                    }
                },
                _ => additional_fields.push(field.clone()),
            }
        }

        Ok(Self {
            name,
            side,
            screen_creation_resolution,
            gen_arrow,
            additional_fields,
            source: block.source.clone(),
            line: block.line,
        })
    }
}

/// Projects `ControlBarScheme` blocks from an already preprocessed INI document.
///
/// This entry point lets VFS-backed callers resolve include directives with their own loader
/// before sharing the typed scheme parser.
///
/// # Errors
///
/// Returns an INI schema error if any known field has an invalid value.
pub fn control_bar_schemes_from_document(
    document: &IniDocument,
) -> Result<Vec<ControlBarSchemeDefinition>, ControlBarSchemeError> {
    let parsed = SchemaRegistry::default().parse_document(document)?;
    parsed
        .iter()
        .filter(|block| block.kind == "ControlBarScheme")
        .map(ControlBarSchemeDefinition::from_parsed_block)
        .collect()
}

/// Parses `ControlBarScheme` definitions while retaining their unported fields.
///
/// # Errors
///
/// Returns an INI schema error if any document block contains a malformed known field.
pub fn parse_control_bar_schemes(
    source: &str,
    path: &str,
) -> Result<Vec<ControlBarSchemeDefinition>, ControlBarSchemeError> {
    let document = crate::parse_ini(source, path)?;
    control_bar_schemes_from_document(&document)
}

/// Selects the scheme using the upstream side and horizontal-resolution preference.
///
/// A small control bar appends `Small` to the player side. An empty player side maps to
/// `Observer`, except the small suffix is appended first, matching the upstream call order.
/// Among schemes for that side, the scheme with the largest authored horizontal resolution wins;
/// if no side matches, the named `Default` scheme is returned.
#[must_use]
pub fn select_control_bar_scheme<'a>(
    schemes: &'a [ControlBarSchemeDefinition],
    player_side: &str,
    use_small: bool,
) -> Option<&'a ControlBarSchemeDefinition> {
    let mut wanted_side = player_side.to_owned();
    if use_small {
        wanted_side.push_str("Small");
    }
    if wanted_side.is_empty() {
        wanted_side.push_str("Observer");
    }

    let mut selected: Option<&ControlBarSchemeDefinition> = None;
    for scheme in schemes {
        if !scheme.side.eq_ignore_ascii_case(&wanted_side) {
            continue;
        }
        let Some(resolution) = scheme.screen_creation_resolution else {
            continue;
        };
        let is_better = selected.is_none_or(|current| {
            current
                .screen_creation_resolution
                .is_none_or(|current_resolution| resolution[0] > current_resolution[0])
        });
        if is_better {
            selected = Some(scheme);
        }
    }

    selected.or_else(|| {
        schemes
            .iter()
            .find(|scheme| scheme.name.eq_ignore_ascii_case("Default"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parser_extracts_gen_arrow_and_preserves_other_scheme_fields() {
        let source = "ControlBarScheme AmericaLow\nSide = America\nScreenCreationRes = X:800 Y:600\nGenArrow = AmericaArrow\nQueueImage = QueueSmall\nEnd\n";
        let schemes = parse_control_bar_schemes(source, "ControlBarScheme.ini").unwrap();
        assert_eq!(schemes.len(), 1);
        let scheme = &schemes[0];
        assert_eq!(scheme.name, "AmericaLow");
        assert_eq!(scheme.side, "America");
        assert_eq!(scheme.screen_creation_resolution, Some([800.0, 600.0]));
        assert_eq!(scheme.gen_arrow.as_deref(), Some("AmericaArrow"));
        assert_eq!(scheme.additional_fields[0].name, "QueueImage");
        assert_eq!(
            scheme.additional_fields[0].value,
            IniValue::Tokens(vec!["QueueSmall".to_owned()])
        );
    }

    #[test]
    fn selection_prefers_largest_horizontal_resolution_for_side() {
        let schemes = parse_control_bar_schemes(
            "ControlBarScheme Default\nSide = Observer\nScreenCreationRes = X:800 Y:600\nGenArrow = DefaultArrow\nEnd\nControlBarScheme AmericaLow\nSide = America\nScreenCreationRes = X:800 Y:600\nGenArrow = ArrowLow\nEnd\nControlBarScheme AmericaHigh\nSide = america\nScreenCreationRes = X:1920 Y:1080\nGenArrow = ArrowHigh\nEnd\nControlBarScheme AmericaSmall\nSide = AmericaSmall\nScreenCreationRes = X:800 Y:600\nGenArrow = ArrowSmall\nEnd\n",
            "ControlBarScheme.ini",
        )
        .unwrap();
        let selected = select_control_bar_scheme(&schemes, "America", false).unwrap();
        assert_eq!(selected.name, "AmericaHigh");
        assert_eq!(selected.gen_arrow.as_deref(), Some("ArrowHigh"));
        let small = select_control_bar_scheme(&schemes, "America", true).unwrap();
        assert_eq!(small.name, "AmericaSmall");
        let observer = select_control_bar_scheme(&schemes, "", false).unwrap();
        assert_eq!(observer.name, "Default");
    }

    #[test]
    fn selection_falls_back_to_default_when_player_side_is_absent() {
        let schemes = parse_control_bar_schemes(
            "ControlBarScheme Default\nSide = Observer\nScreenCreationRes = X:800 Y:600\nGenArrow = DefaultArrow\nEnd\nControlBarScheme China\nSide = China\nScreenCreationRes = X:1024 Y:768\nEnd\n",
            "ControlBarScheme.ini",
        )
        .unwrap();
        assert_eq!(
            select_control_bar_scheme(&schemes, "Unknown", false)
                .and_then(|scheme| scheme.gen_arrow.as_deref()),
            Some("DefaultArrow")
        );
    }

    #[test]
    fn malformed_resolution_is_rejected() {
        let error = parse_control_bar_schemes(
            "ControlBarScheme Broken\nSide = America\nScreenCreationRes = X:0 Y:600\nEnd\n",
            "ControlBarScheme.ini",
        )
        .unwrap_err();
        assert!(matches!(
            error,
            ControlBarSchemeError::InvalidResolution { .. }
        ));
    }
}
