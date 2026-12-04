//! Tokenizer for SAGE INI files.
//!
//! This module preserves quoted strings as single tokens and strips comments
//! only outside quoted strings. Directive expansion and `FieldParse` dispatch
//! are implemented by higher-level parser stages.

/// One token with its 1-based source line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IniToken {
    /// Token text without surrounding quote delimiters.
    pub value: String,
    /// 1-based source line.
    pub line: usize,
}

/// Tokenization errors.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TokenizeError {
    /// A quoted string was not terminated before end of input.
    #[error("unterminated quoted string at line {line}")]
    UnterminatedString {
        /// 1-based source line.
        line: usize,
    },
}

/// Splits INI source into tokens, treating braces, commas and equals as
/// standalone tokens and preserving quoted strings containing whitespace.
///
/// # Errors
///
/// Returns [`TokenizeError::UnterminatedString`] when a quoted value is not closed.
pub fn tokenize(source: &str) -> Result<Vec<IniToken>, TokenizeError> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut line = 1_usize;
    let mut token_line = 1_usize;
    let mut chars = source.chars().peekable();
    let mut quoted = false;
    let mut quote_line = 1_usize;

    while let Some(ch) = chars.next() {
        if quoted {
            match ch {
                '"' => {
                    tokens.push(IniToken {
                        value: std::mem::take(&mut current),
                        line: quote_line,
                    });
                    quoted = false;
                }
                '\\' if chars.peek() == Some(&'"') => {
                    current.push('"');
                    chars.next();
                }
                '\n' => {
                    current.push(ch);
                    line += 1;
                }
                _ => current.push(ch),
            }
            continue;
        }

        if ch == ';' || (ch == '/' && chars.peek() == Some(&'/')) {
            if !current.is_empty() {
                tokens.push(IniToken {
                    value: std::mem::take(&mut current),
                    line: token_line,
                });
            }
            if ch == '/' {
                chars.next();
            }
            for comment_char in chars.by_ref() {
                if comment_char == '\n' {
                    line += 1;
                    break;
                }
            }
            continue;
        }

        if ch == '"' {
            if !current.is_empty() {
                tokens.push(IniToken {
                    value: std::mem::take(&mut current),
                    line: token_line,
                });
            }
            quoted = true;
            quote_line = line;
            continue;
        }

        if ch.is_whitespace() {
            if ch == '\n' {
                line += 1;
            }
            if !current.is_empty() {
                tokens.push(IniToken {
                    value: std::mem::take(&mut current),
                    line: token_line,
                });
            }
            continue;
        }

        if matches!(ch, '{' | '}' | ',' | '=') {
            if !current.is_empty() {
                tokens.push(IniToken {
                    value: std::mem::take(&mut current),
                    line: token_line,
                });
            }
            tokens.push(IniToken {
                value: ch.to_string(),
                line,
            });
            continue;
        }

        if current.is_empty() {
            token_line = line;
        }
        current.push(ch);
    }

    if quoted {
        return Err(TokenizeError::UnterminatedString { line: quote_line });
    }
    if !current.is_empty() {
        tokens.push(IniToken {
            value: current,
            line: token_line,
        });
    }
    Ok(tokens)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quoted_values_keep_spaces_and_comment_markers() {
        let tokens = tokenize("Name = \"Alpha // Bravo\" ; ignored\nNext = 2").unwrap();
        let values: Vec<_> = tokens.into_iter().map(|token| token.value).collect();
        assert_eq!(values, ["Name", "=", "Alpha // Bravo", "Next", "=", "2"]);
    }

    #[test]
    fn braces_and_commas_are_separate_tokens() {
        let tokens = tokenize("Object { Values = 1, 2 }").unwrap();
        let values: Vec<_> = tokens.into_iter().map(|token| token.value).collect();
        assert_eq!(values, ["Object", "{", "Values", "=", "1", ",", "2", "}"]);
    }

    #[test]
    fn unterminated_quote_reports_start_line() {
        let error = tokenize("Name = ok\nText = \"unfinished").unwrap_err();
        assert_eq!(error, TokenizeError::UnterminatedString { line: 2 });
    }
}
