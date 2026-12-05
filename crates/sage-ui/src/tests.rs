//! Tests for the string table readers and the `GameText` manager.

use crate::csf::{self, CSF_ID, CSF_LABEL, CSF_STRING, CSF_STRINGWITHWAVE, CsfError, parse_csf};
use crate::gametext::{FormatArg, GameText, format_text};
use crate::strfile::{StrFileError, parse_string_table};

fn push_u32(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_le_bytes());
}

/// A label and the string records it carries, each with an optional wave name.
type TestLabel<'a> = (&'a str, &'a [(&'a str, Option<&'a str>)]);

/// Builds a compiled table with one label that may carry several string records.
fn build_csf(language: u32, labels: &[TestLabel<'_>]) -> Vec<u8> {
    let mut out = Vec::new();
    push_u32(&mut out, CSF_ID);
    push_u32(&mut out, 3);
    push_u32(&mut out, u32::try_from(labels.len()).unwrap());
    let strings: usize = labels.iter().map(|(_, strings)| strings.len()).sum();
    push_u32(&mut out, u32::try_from(strings).unwrap());
    push_u32(&mut out, 0);
    push_u32(&mut out, language);
    for (label, strings) in labels {
        push_u32(&mut out, CSF_LABEL);
        push_u32(&mut out, u32::try_from(strings.len()).unwrap());
        push_u32(&mut out, u32::try_from(label.len()).unwrap());
        out.extend_from_slice(label.as_bytes());
        for (text, wave) in *strings {
            let units: Vec<u16> = text.encode_utf16().collect();
            let id = if wave.is_some() {
                CSF_STRINGWITHWAVE
            } else {
                CSF_STRING
            };
            push_u32(&mut out, id);
            push_u32(&mut out, u32::try_from(units.len()).unwrap());
            for unit in &units {
                out.extend_from_slice(&(!unit).to_le_bytes());
            }
            if let Some(wave) = wave {
                push_u32(&mut out, u32::try_from(wave.len()).unwrap());
                out.extend_from_slice(wave.as_bytes());
            }
        }
    }
    out
}

#[test]
fn parses_header_labels_and_complemented_text() {
    let bytes = build_csf(9, &[("GUI:Hello", &[("Hello world", None)])]);
    let table = parse_csf(&bytes).expect("valid table");
    assert_eq!(table.version, 3);
    assert_eq!(table.language, 9);
    assert_eq!(table.declared_labels, 1);
    assert_eq!(table.declared_strings, 1);
    assert_eq!(table.entries.len(), 1);
    let entry = table.get("gui:hello").expect("case-insensitive lookup");
    assert_eq!(entry.label, "GUI:Hello");
    assert_eq!(entry.text, "Hello world");
    assert_eq!(entry.speech, "");
}

#[test]
fn keeps_the_first_string_and_the_first_wave_name() {
    let bytes = build_csf(
        9,
        &[(
            "GUI:Multi",
            &[
                ("First", Some("first_wave")),
                ("Second", Some("second_wave")),
            ],
        )],
    );
    let table = parse_csf(&bytes).expect("valid table");
    let entry = table.get("GUI:Multi").expect("label");
    assert_eq!(entry.text, "First");
    assert_eq!(entry.speech, "first_wave");
    assert_eq!(table.declared_strings, 2);
}

#[test]
fn collapses_whitespace_and_decodes_non_ascii_units() {
    let bytes = build_csf(
        4,
        &[
            ("GUI:Spacing", &[("  Two   words \n and\tmore  ", None)]),
            ("GUI:Localized", &[("Grüße aus Übersee", None)]),
        ],
    );
    let table = parse_csf(&bytes).expect("valid table");
    assert_eq!(
        table.get("GUI:Spacing").expect("label").text,
        "Two words\nand\tmore"
    );
    assert_eq!(
        table.get("GUI:Localized").expect("label").text,
        "Grüße aus Übersee"
    );
}

#[test]
fn rejects_malformed_tables() {
    assert_eq!(
        parse_csf(&[0_u8; 4]).unwrap_err(),
        CsfError::TruncatedHeader {
            expected: 24,
            actual: 4
        }
    );

    let mut bad_signature = build_csf(9, &[]);
    bad_signature[0] = b'X';
    assert!(matches!(
        parse_csf(&bad_signature),
        Err(CsfError::BadSignature { .. })
    ));

    let bytes = build_csf(9, &[("GUI:Hello", &[("Hello", None)])]);
    assert!(matches!(
        parse_csf(&bytes[..bytes.len() - 4]),
        Err(CsfError::Overrun { .. })
    ));

    let mut bad_label = bytes.clone();
    bad_label[24] = b'X';
    assert!(matches!(
        parse_csf(&bad_label),
        Err(CsfError::BadLabelRecord { .. })
    ));

    let mut bad_string = bytes;
    // 24 header + 8 label record words + 9 label bytes = the first string record.
    bad_string[45] = b'X';
    assert!(matches!(
        parse_csf(&bad_string),
        Err(CsfError::BadStringRecord { .. })
    ));
}

#[test]
fn text_tables_handle_escapes_wave_names_and_duplicates() {
    let source = "\
// A comment
GUI:One
\"Line one\\nline \\\"two\\\"\" wave_1
END

GUI:Two
\"Second\" second_wave
END

GUI:ONE
\"Duplicate is ignored\"
END
";
    let entries = parse_string_table(source).expect("valid table");
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].label, "GUI:One");
    assert_eq!(entries[0].text, "Line one\nline \"two\"");
    // A wave name ending in a digit gets the upstream `e` suffix.
    assert_eq!(entries[0].speech, "wave_1e");
    assert_eq!(entries[1].speech, "second_wave");
}

#[test]
fn text_tables_require_end_and_closing_quote() {
    let missing_end = "GUI:Broken\n\"Text\"\n";
    assert!(matches!(
        parse_string_table(missing_end),
        Err(StrFileError::UnexpectedEnd { .. })
    ));

    let unterminated = "GUI:Broken\n\"Text\nEND\n";
    assert!(matches!(
        parse_string_table(unterminated),
        Err(StrFileError::UnterminatedString { .. })
    ));
}

#[test]
fn manager_prefers_global_table_and_reports_missing_labels() {
    let mut text = GameText::new();
    let bytes = build_csf(9, &[("GUI:Hello", &[("Hello", Some("hello_wave"))])]);
    assert_eq!(text.load_csf(&bytes).expect("load table"), 1);
    assert!(!text.is_empty());
    assert_eq!(text.len(), 1);
    assert_eq!(text.lookup("gui:HELLO"), Some("Hello"));
    assert_eq!(text.speech("GUI:hello"), Some("hello_wave"));
    assert_eq!(text.fetch("GUI:Hello"), "Hello");
    assert_eq!(text.fetch("GUI:Absent"), "MISSING: 'GUI:Absent'");
    assert_eq!(text.fetch("GUI:Absent"), "MISSING: 'GUI:Absent'");
    assert_eq!(text.missing_labels(), ["MISSING: 'GUI:Absent'"]);
    assert_eq!(text.fetch_or("GUI:Absent", "fallback"), "fallback");
}

#[test]
fn empty_manager_returns_the_failed_string() {
    let mut text = GameText::new();
    assert_eq!(text.fetch("GUI:Hello"), crate::gametext::FAILED_TEXT);
    assert_eq!(text.language(), csf::LANGUAGE_ID_US);
    assert_eq!(text.expected_csf_version(), csf::CSF_VERSION);
    assert_eq!(text.csf_signature(), csf::CSF_ID);
}

#[test]
fn map_table_is_searched_after_the_global_table_and_can_be_reset() {
    let mut text = GameText::new();
    text.load_csf(&build_csf(9, &[("GUI:Global", &[("Global", None)])]))
        .expect("global table");
    assert_eq!(
        text.load_map_string_table("MAP:Objective\n\"Take the hill\"\nEND\n")
            .expect("map table"),
        1
    );
    assert_eq!(text.map_len(), 1);
    assert_eq!(text.lookup("MAP:Objective"), Some("Take the hill"));
    // A global label wins over a map label with the same name.
    text.load_map_string_table("GUI:Global\n\"Shadowed\"\nEND\n")
        .expect("map table");
    assert_eq!(text.lookup("GUI:Global"), Some("Global"));
    text.reset();
    assert_eq!(text.map_len(), 0);
}

#[test]
fn prefix_queries_return_sorted_labels() {
    let mut text = GameText::new();
    text.load_csf(&build_csf(
        9,
        &[
            ("GUI:Two", &[("two", None)]),
            ("GUI:One", &[("one", None)]),
            ("MAP:Other", &[("other", None)]),
        ],
    ))
    .expect("table");
    assert_eq!(text.labels_with_prefix("GUI:"), ["GUI:One", "GUI:Two"]);
    assert_eq!(text.labels_with_prefix("MAP:"), ["MAP:Other"]);
    assert_eq!(text.labels_with_prefix("Nothing:").len(), 0);
}

#[test]
fn formatted_lookups_use_printf_conversions() {
    let mut text = GameText::new();
    text.load_csf(&build_csf(
        9,
        &[
            ("GUI:Count", &[("Players: %d", None)]),
            ("GUI:Named", &[("Hello, %s!", None)]),
        ],
    ))
    .expect("table");
    assert_eq!(
        text.fetch_format("GUI:Count", &[FormatArg::Int(4)]),
        Some("Players: 4".to_owned())
    );
    assert_eq!(text.fetch_format("GUI:Missing", &[]), None);
    assert_eq!(
        text.fetch_or_format("GUI:Missing", "<%s>", &[FormatArg::Text("none".to_owned())]),
        "<none>"
    );
    assert_eq!(
        text.fetch_or_format("GUI:Named", "<%s>", &[FormatArg::Text("Bob".to_owned())]),
        "Hello, Bob!"
    );
}

#[test]
fn format_text_supports_flags_precision_and_literals() {
    assert_eq!(
        format_text(
            "%05d/%+d/%.2f/%x/%%",
            &[
                FormatArg::Int(42),
                FormatArg::Int(7),
                FormatArg::Float(1.5),
                FormatArg::Int(255),
            ]
        ),
        "00042/+7/1.50/ff/%"
    );
    assert_eq!(
        format_text(
            "%-4s|%.3s|%c",
            &[
                FormatArg::Text("ab".to_owned()),
                FormatArg::Text("abcdef".to_owned()),
                FormatArg::Char('Z'),
            ]
        ),
        "ab  |abc|Z"
    );
    // A conversion with no argument is emitted literally instead of panicking.
    assert_eq!(format_text("%d %s", &[]), "%d %s");
}
