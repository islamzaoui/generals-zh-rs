//! INI include and object-like macro expansion.
//!
//! Includes resolve relative to the including virtual file. Macro definitions are shared
//! across included files and expanded outside quoted strings and comments.

use std::collections::{BTreeMap, BTreeSet};

use sage_vfs::{VirtualFileSystem, normalize_vfs_path};

use crate::IniError;

/// Original source location corresponding to one preprocessed output line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceLocation {
    /// Original virtual or filesystem path.
    pub file: String,
    /// 1-based line in the original source file.
    pub line: usize,
}

/// Expanded source and a line map back to its original files.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PreprocessedIni {
    /// Expanded INI source.
    pub source: String,
    /// One source location for each output line.
    pub source_map: Vec<SourceLocation>,
}

/// Configurable INI preprocessor.
#[derive(Debug, Clone, Copy)]
pub struct IniPreprocessor {
    /// Maximum nested include depth.
    pub max_include_depth: usize,
    /// Maximum recursive macro expansion depth.
    pub max_macro_depth: usize,
}

impl Default for IniPreprocessor {
    fn default() -> Self {
        Self {
            max_include_depth: 32,
            max_macro_depth: 32,
        }
    }
}

impl IniPreprocessor {
    /// Expands includes and object-like macros using the supplied include loader.
    ///
    /// The loader receives a normalized virtual path and returns None when it does not exist.
    ///
    /// # Errors
    ///
    /// Returns errors for malformed directives, missing includes, cycles, or recursive macros.
    pub fn preprocess_with_loader<F>(
        &self,
        root_file: &str,
        root_source: &str,
        mut loader: F,
    ) -> Result<PreprocessedIni, IniError>
    where
        F: FnMut(&str) -> Result<Option<String>, String>,
    {
        let mut output = PreprocessedIni::default();
        let mut macros = BTreeMap::new();
        let mut stack = Vec::new();
        let mut pragma_once = BTreeSet::new();
        self.expand_file(
            root_file,
            root_source,
            &mut loader,
            &mut macros,
            &mut stack,
            &mut pragma_once,
            &mut output,
        )?;
        Ok(output)
    }

    fn expand_file<F>(
        &self,
        file: &str,
        source: &str,
        loader: &mut F,
        macros: &mut BTreeMap<String, String>,
        stack: &mut Vec<String>,
        pragma_once: &mut BTreeSet<String>,
        output: &mut PreprocessedIni,
    ) -> Result<(), IniError>
    where
        F: FnMut(&str) -> Result<Option<String>, String>,
    {
        let canonical = normalize_vfs_path(file);
        if canonical.is_empty() {
            return Err(preprocessor_error(file, 1, "invalid virtual file path"));
        }
        if pragma_once.contains(&canonical) {
            return Ok(());
        }
        if stack.iter().any(|entry| entry == &canonical) {
            return Err(IniError::IncludeCycle { path: canonical });
        }
        if stack.len() >= self.max_include_depth {
            return Err(IniError::IncludeDepthExceeded { path: canonical });
        }

        stack.push(canonical.clone());
        for (index, raw_line) in source.lines().enumerate() {
            let line_number = index + 1;
            let trimmed = raw_line.trim_start();
            if let Some(directive) = trimmed.strip_prefix('#') {
                let directive = directive.trim_start();
                let (name, rest) = split_first_word(directive);
                match name {
                    "include" => {
                        let expanded = expand_macros(rest.trim(), macros, self.max_macro_depth)
                            .map_err(|message| preprocessor_error(file, line_number, &message))?;
                        let include = parse_include_argument(&expanded).ok_or_else(|| {
                            preprocessor_error(
                                file,
                                line_number,
                                "expected a quoted or bare include path",
                            )
                        })?;
                        let include_path =
                            resolve_include_path(file, include).ok_or_else(|| {
                                preprocessor_error(
                                    file,
                                    line_number,
                                    "include path escapes the virtual root",
                                )
                            })?;
                        let included =
                            loader(&include_path).map_err(|message| IniError::Include {
                                file: file.to_owned(),
                                path: include_path.clone(),
                                line: line_number,
                                message,
                            })?;
                        let included = included.ok_or_else(|| IniError::Include {
                            file: file.to_owned(),
                            path: include_path.clone(),
                            line: line_number,
                            message: "file not found".to_owned(),
                        })?;
                        self.expand_file(
                            &include_path,
                            &included,
                            loader,
                            macros,
                            stack,
                            pragma_once,
                            output,
                        )?;
                    }
                    "define" => {
                        let (macro_name, value) = split_first_word(rest);
                        if !valid_identifier(macro_name) || macro_name.contains('(') {
                            return Err(preprocessor_error(
                                file,
                                line_number,
                                "invalid object-like macro name",
                            ));
                        }
                        let _ = macros.insert(
                            macro_name.to_owned(),
                            strip_comment(value).trim().to_owned(),
                        );
                    }
                    "undef" => {
                        let (macro_name, trailing) = split_first_word(rest);
                        if !valid_identifier(macro_name) || !trailing.trim().is_empty() {
                            return Err(preprocessor_error(
                                file,
                                line_number,
                                "expected one macro name",
                            ));
                        }
                        let _ = macros.remove(macro_name);
                    }
                    "pragma" if rest.trim() == "once" => {
                        pragma_once.insert(canonical.clone());
                    }
                    "" => {}
                    other => {
                        return Err(preprocessor_error(
                            file,
                            line_number,
                            &format!("unsupported directive #{other}"),
                        ));
                    }
                }
            } else {
                let expanded = expand_macros(raw_line, macros, self.max_macro_depth)
                    .map_err(|message| preprocessor_error(file, line_number, &message))?;
                output.source.push_str(&expanded);
                output.source.push('\n');
                output.source_map.push(SourceLocation {
                    file: file.to_owned(),
                    line: line_number,
                });
            }
        }
        let _ = stack.pop();
        Ok(())
    }
}

/// Expands a root INI file and all of its includes through the layered VFS.
///
/// Files are decoded lossily as UTF-8; the game INI data is predominantly ASCII.
///
/// # Errors
///
/// Returns a VFS read error or preprocessing error.
pub fn preprocess_vfs(
    vfs: &VirtualFileSystem,
    root_file: &str,
) -> Result<PreprocessedIni, IniError> {
    let root_path = normalize_vfs_path(root_file);
    if root_path.is_empty() {
        return Err(preprocessor_error(
            root_file,
            1,
            "invalid virtual file path",
        ));
    }
    let root = vfs.read(&root_path)?.ok_or_else(|| IniError::Include {
        file: "<root>".to_owned(),
        path: root_path.clone(),
        line: 1,
        message: "file not found".to_owned(),
    })?;
    let source = String::from_utf8_lossy(&root).into_owned();
    IniPreprocessor::default().preprocess_with_loader(&root_path, &source, |path| {
        vfs.read(path)
            .map(|bytes| bytes.map(|data| String::from_utf8_lossy(&data).into_owned()))
            .map_err(|error| error.to_string())
    })
}

fn split_first_word(value: &str) -> (&str, &str) {
    let trimmed = value.trim_start();
    let end = trimmed.find(char::is_whitespace).unwrap_or(trimmed.len());
    (&trimmed[..end], &trimmed[end..])
}

fn parse_include_argument(value: &str) -> Option<&str> {
    let value = strip_comment(value).trim();
    if let Some(quoted) = value.strip_prefix('"') {
        let end = quoted.find('"')?;
        if !quoted[end + 1..].trim().is_empty() {
            return None;
        }
        Some(&quoted[..end])
    } else {
        value.split_whitespace().next()
    }
}

fn resolve_include_path(current_file: &str, requested: &str) -> Option<String> {
    if requested.contains('\0') {
        return None;
    }
    let requested = requested.replace('\\', "/");
    let combined = if requested.starts_with('/') {
        requested.trim_start_matches('/').to_owned()
    } else if let Some((directory, _)) = current_file.rsplit_once('/') {
        format!("{directory}/{requested}")
    } else {
        requested
    };
    let mut components = Vec::new();
    for component in combined.split('/') {
        match component {
            "" | "." => {}
            ".." => {
                components.pop()?;
            }
            value => components.push(value.to_ascii_lowercase()),
        }
    }
    (!components.is_empty()).then(|| components.join("/"))
}

fn strip_comment(value: &str) -> &str {
    let bytes = value.as_bytes();
    let mut quoted = false;
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'"' if index == 0 || bytes[index - 1] != b'\\' => quoted = !quoted,
            b';' if !quoted => return &value[..index],
            b'/' if !quoted && bytes.get(index + 1) == Some(&b'/') => return &value[..index],
            _ => {}
        }
        index += 1;
    }
    value
}

fn expand_macros(
    source: &str,
    macros: &BTreeMap<String, String>,
    max_depth: usize,
) -> Result<String, String> {
    fn expand(
        source: &str,
        macros: &BTreeMap<String, String>,
        stack: &mut BTreeSet<String>,
        depth: usize,
        max_depth: usize,
    ) -> Result<String, String> {
        if depth > max_depth {
            return Err("macro expansion depth exceeded".to_owned());
        }
        let chars = source.chars().collect::<Vec<_>>();
        let mut result = String::with_capacity(source.len());
        let mut index = 0;
        let mut quoted = false;
        while index < chars.len() {
            let ch = chars[index];
            if ch == '"' && (index == 0 || chars[index - 1] != '\\') {
                quoted = !quoted;
                result.push(ch);
                index += 1;
                continue;
            }
            if !quoted && ch == ';' {
                result.extend(chars[index..].iter());
                break;
            }
            if !quoted && ch == '/' && chars.get(index + 1) == Some(&'/') {
                result.extend(chars[index..].iter());
                break;
            }
            if !quoted && (ch.is_ascii_alphabetic() || ch == '_') {
                let start = index;
                index += 1;
                while index < chars.len()
                    && (chars[index].is_ascii_alphanumeric() || chars[index] == '_')
                {
                    index += 1;
                }
                let identifier = chars[start..index].iter().collect::<String>();
                if let Some(replacement) = macros.get(&identifier) {
                    if !stack.insert(identifier.clone()) {
                        return Err(format!("recursive macro expansion for {identifier}"));
                    }
                    result.push_str(&expand(replacement, macros, stack, depth + 1, max_depth)?);
                    stack.remove(&identifier);
                } else {
                    result.push_str(&identifier);
                }
                continue;
            }
            result.push(ch);
            index += 1;
        }
        Ok(result)
    }

    expand(source, macros, &mut BTreeSet::new(), 0, max_depth)
}

fn valid_identifier(value: &str) -> bool {
    let mut chars = value.chars();
    chars
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
        && chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
}

fn preprocessor_error(file: &str, line: usize, message: &str) -> IniError {
    IniError::Preprocessor {
        file: file.to_owned(),
        line,
        message: message.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expands_object_macros_but_not_quoted_text_or_comments() {
        let source = r#"#define START 10
GameData
FixedSeed = START
Label = "START"
Count = START ; START
End
"#;
        let expanded = IniPreprocessor::default()
            .preprocess_with_loader("Data/INI/GameData.ini", source, |_| Ok(None))
            .unwrap();
        assert!(expanded.source.contains("FixedSeed = 10"));
        assert!(expanded.source.contains("Label = \"START\""));
        assert!(expanded.source.contains("Count = 10 ; START"));
    }

    #[test]
    fn includes_are_relative_and_share_macro_definitions() {
        let root = "#define VALUE 42\n#include \"sub/extra.ini\"\n";
        let expanded = IniPreprocessor::default()
            .preprocess_with_loader("Data/INI/root.ini", root, |path| {
                assert_eq!(path, "data/ini/sub/extra.ini");
                Ok(Some("GameData\nFixedSeed = VALUE\nEnd\n".to_owned()))
            })
            .unwrap();
        assert!(expanded.source.contains("FixedSeed = 42"));
        assert_eq!(expanded.source_map[0].file, "data/ini/sub/extra.ini");
    }

    #[test]
    fn detects_recursive_includes_and_macro_cycles() {
        let cycle = IniPreprocessor::default().preprocess_with_loader(
            "a.ini",
            "#include b.ini\n",
            |path| match path {
                "a.ini" => Ok(Some("#include b.ini\n".to_owned())),
                "b.ini" => Ok(Some("#include a.ini\n".to_owned())),
                _ => Ok(None),
            },
        );
        assert!(matches!(cycle, Err(IniError::IncludeCycle { .. })));

        let macros = IniPreprocessor::default().preprocess_with_loader(
            "a.ini",
            "#define A B\n#define B A\nGameData\nFixedSeed = A\nEnd\n",
            |_| Ok(None),
        );
        assert!(matches!(macros, Err(IniError::Preprocessor { .. })));
    }

    #[test]
    fn pragma_once_skips_repeated_includes() {
        let source = "#include child.ini\n#include child.ini\n";
        let expanded = IniPreprocessor::default()
            .preprocess_with_loader("root.ini", source, |path| {
                assert_eq!(path, "child.ini");
                Ok(Some(
                    "#pragma once\nGameData\nWindowed = Yes\nEnd\n".to_owned(),
                ))
            })
            .unwrap();
        assert_eq!(expanded.source.matches("Windowed").count(), 1);
    }

    #[test]
    fn rejects_parent_directory_include_traversal() {
        let result = IniPreprocessor::default().preprocess_with_loader(
            "Data/INI/root.ini",
            "#include ../../../outside.ini\n",
            |_| Ok(None),
        );
        assert!(matches!(result, Err(IniError::Preprocessor { .. })));
    }
}
