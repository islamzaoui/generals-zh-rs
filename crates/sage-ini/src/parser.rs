//! Line-oriented INI block parser.

use std::collections::BTreeMap;

use crate::preprocessor::{PreprocessedIni, SourceLocation};
use crate::tokenizer::tokenize;
use crate::{IniEntry, IniError};

/// One parsed top-level INI block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IniBlock {
    /// Exact, case-sensitive block type token.
    pub kind: String,
    /// Optional block name following the type token.
    pub name: Option<String>,
    /// Ordered raw field entries.
    pub entries: Vec<IniEntry>,
    /// Source file containing the block declaration.
    pub source: String,
    /// 1-based source line containing the block declaration.
    pub line: usize,
}

/// Parsed INI file, preserving source block and field order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IniDocument {
    /// Blocks in source order.
    pub blocks: Vec<IniBlock>,
}

impl IniDocument {
    /// Returns blocks whose type exactly matches the requested token.
    pub fn blocks_of_kind<'a>(&'a self, kind: &'a str) -> impl Iterator<Item = &'a IniBlock> + 'a {
        self.blocks.iter().filter(move |block| block.kind == kind)
    }
}

/// Tokenizes and parses a standalone INI source string.
///
/// # Errors
///
/// Returns a tokenizer, header, or missing-End error with source location.
pub fn parse_ini(source: &str, file: &str) -> Result<IniDocument, IniError> {
    parse_internal(source, file, None)
}

/// Parses text after include and macro processing.
///
/// # Errors
///
/// Returns a tokenizer, header, or missing-End error with the original include source location.
pub fn parse_preprocessed(input: &PreprocessedIni) -> Result<IniDocument, IniError> {
    parse_internal(&input.source, "<preprocessed>", Some(&input.source_map))
}

fn parse_internal(
    source: &str,
    default_file: &str,
    source_map: Option<&[SourceLocation]>,
) -> Result<IniDocument, IniError> {
    let tokens = tokenize(source).map_err(|source| {
        let source_line = match &source {
            crate::tokenizer::TokenizeError::UnterminatedString { line } => *line,
        };
        let file = source_map
            .and_then(|map| map.get(source_line.saturating_sub(1)))
            .map_or_else(|| default_file.to_owned(), |location| location.file.clone());
        IniError::Tokenize { file, source }
    })?;
    let mut lines = BTreeMap::<usize, Vec<String>>::new();
    for token in tokens {
        lines.entry(token.line).or_default().push(token.value);
    }

    let mut document = IniDocument::default();
    let mut current: Option<IniBlock> = None;
    let mut last_location = SourceLocation {
        file: default_file.to_owned(),
        line: 1,
    };

    for (logical_line, raw_tokens) in lines {
        let location = source_map
            .and_then(|map| map.get(logical_line.saturating_sub(1)))
            .cloned()
            .unwrap_or_else(|| SourceLocation {
                file: default_file.to_owned(),
                line: logical_line,
            });
        last_location = location.clone();

        let line_tokens = raw_tokens;
        let Some(first) = line_tokens.first() else {
            continue;
        };

        if current.is_some() {
            if first.eq_ignore_ascii_case("End") {
                if let Some(completed) = current.take() {
                    document.blocks.push(completed);
                }
                continue;
            }

            let values_start = usize::from(
                line_tokens.get(1).is_some_and(|token| token == "="),
            ) + 1;
            if let Some(block) = current.as_mut() {
                block.entries.push(IniEntry {
                    key: first.clone(),
                    values: line_tokens.into_iter().skip(values_start).collect(),
                    line: location.line,
                });
            }
        } else {
            if first.eq_ignore_ascii_case("End") {
                return Err(IniError::UnexpectedEnd {
                    file: location.file,
                    line: location.line,
                });
            }
            if line_tokens.len() > 2 {
                return Err(IniError::InvalidBlockHeader {
                    file: location.file,
                    line: location.line,
                });
            }

            current = Some(IniBlock {
                kind: first.clone(),
                name: line_tokens.get(1).cloned(),
                entries: Vec::new(),
                source: location.file,
                line: location.line,
            });
        }
    }

    if let Some(block) = current {
        return Err(IniError::UnexpectedEof {
            file: block.source,
            line: last_location.line,
        });
    }

    Ok(document)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ordered_blocks_and_fields() {
        let source = r#"GameData
  Windowed = Yes
  XResolution = 1920
End
Rank 1
  SkillPointsNeeded = 10
End
"#;
        let document = parse_ini(source, "GameData.ini").unwrap();
        assert_eq!(document.blocks.len(), 2);
        assert_eq!(document.blocks[0].kind, "GameData");
        assert_eq!(document.blocks[0].entries[0].key, "Windowed");
        assert_eq!(document.blocks[0].entries[0].values, ["Yes"]);
        assert_eq!(document.blocks[1].name.as_deref(), Some("1"));
    }

    #[test]
    fn reports_missing_end_and_unexpected_end() {
        assert!(matches!(
            parse_ini("GameData\nWindowed = Yes\n", "GameData.ini"),
            Err(IniError::UnexpectedEof { .. })
        ));
        assert!(matches!(
            parse_ini("End\n", "GameData.ini"),
            Err(IniError::UnexpectedEnd { .. })
        ));
    }

    #[test]
    fn parses_field_values_without_equals_for_legacy_lines() {
        let document = parse_ini(
            "CommandMap\n  Attack ButtonOne\nEnd\n",
            "CommandMap.ini",
        )
        .unwrap();
        assert_eq!(document.blocks[0].entries[0].values, ["ButtonOne"]);
    }
}
