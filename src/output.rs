use std::cmp::Ordering;

use clap::ValueEnum;
use serde_json::Value;

#[derive(Clone, Copy, ValueEnum)]
pub enum OutputFormat {
    Json,
    Text,
    Table,
}

pub fn render(value: &Value, format: OutputFormat) -> String {
    match format {
        OutputFormat::Json => json(value),
        OutputFormat::Text => {
            let mut lines = Vec::new();
            text(value, &mut lines);
            lines.join("\n")
        }
        OutputFormat::Table => {
            let mut lines = Vec::new();
            table(value, None, &mut lines);
            lines.join("\n")
        }
    }
}

pub fn json(value: &Value) -> String {
    serde_json::to_string_pretty(value).expect("a JSON value serializes")
}

fn is_scalar(value: &Value) -> bool {
    !matches!(value, Value::Array(_) | Value::Object(_))
}

fn scalar(value: &Value) -> String {
    match value {
        Value::Null => "None".to_owned(),
        Value::Bool(true) => "True".to_owned(),
        Value::Bool(false) => "False".to_owned(),
        Value::String(string) => string.clone(),
        other => other.to_string(),
    }
}

/// Scalars of an object or a list go on one tab-separated line; nested lists
/// and objects follow on their own lines.
fn text(value: &Value, lines: &mut Vec<String>) {
    let children: Vec<&Value> = match value {
        Value::Array(items) => items.iter().collect(),
        Value::Object(map) => map.values().collect(),
        other => {
            lines.push(scalar(other));
            return;
        }
    };
    let scalars: Vec<String> = children
        .iter()
        .filter(|child| is_scalar(child))
        .map(|child| scalar(child))
        .collect();
    if !scalars.is_empty() {
        lines.push(scalars.join("\t"));
    }
    for child in children.into_iter().filter(|child| !is_scalar(child)) {
        text(child, lines);
    }
}

/// Characters that take two terminal columns (East Asian Width W and F), in order.
const WIDE: &[(char, char)] = &[
    ('\u{1100}', '\u{115f}'),
    ('\u{231a}', '\u{231b}'),
    ('\u{2329}', '\u{232a}'),
    ('\u{23e9}', '\u{23ec}'),
    ('\u{23f0}', '\u{23f0}'),
    ('\u{23f3}', '\u{23f3}'),
    ('\u{25fd}', '\u{25fe}'),
    ('\u{2614}', '\u{2615}'),
    ('\u{2630}', '\u{2637}'),
    ('\u{2648}', '\u{2653}'),
    ('\u{267f}', '\u{267f}'),
    ('\u{268a}', '\u{268f}'),
    ('\u{2693}', '\u{2693}'),
    ('\u{26a1}', '\u{26a1}'),
    ('\u{26aa}', '\u{26ab}'),
    ('\u{26bd}', '\u{26be}'),
    ('\u{26c4}', '\u{26c5}'),
    ('\u{26ce}', '\u{26ce}'),
    ('\u{26d4}', '\u{26d4}'),
    ('\u{26ea}', '\u{26ea}'),
    ('\u{26f2}', '\u{26f3}'),
    ('\u{26f5}', '\u{26f5}'),
    ('\u{26fa}', '\u{26fa}'),
    ('\u{26fd}', '\u{26fd}'),
    ('\u{2705}', '\u{2705}'),
    ('\u{270a}', '\u{270b}'),
    ('\u{2728}', '\u{2728}'),
    ('\u{274c}', '\u{274c}'),
    ('\u{274e}', '\u{274e}'),
    ('\u{2753}', '\u{2755}'),
    ('\u{2757}', '\u{2757}'),
    ('\u{2795}', '\u{2797}'),
    ('\u{27b0}', '\u{27b0}'),
    ('\u{27bf}', '\u{27bf}'),
    ('\u{2b1b}', '\u{2b1c}'),
    ('\u{2b50}', '\u{2b50}'),
    ('\u{2b55}', '\u{2b55}'),
    ('\u{2e80}', '\u{303e}'),
    ('\u{3041}', '\u{3247}'),
    ('\u{3250}', '\u{a4c6}'),
    ('\u{a960}', '\u{a97c}'),
    ('\u{ac00}', '\u{d7a3}'),
    ('\u{f900}', '\u{faff}'),
    ('\u{fe10}', '\u{fe19}'),
    ('\u{fe30}', '\u{fe6b}'),
    ('\u{ff01}', '\u{ff60}'),
    ('\u{ffe0}', '\u{ffe6}'),
    ('\u{16fe0}', '\u{1b2fb}'),
    ('\u{1d300}', '\u{1d376}'),
    ('\u{1f004}', '\u{1f004}'),
    ('\u{1f0cf}', '\u{1f0cf}'),
    ('\u{1f18e}', '\u{1f18e}'),
    ('\u{1f191}', '\u{1f19a}'),
    ('\u{1f200}', '\u{1f320}'),
    ('\u{1f32d}', '\u{1f335}'),
    ('\u{1f337}', '\u{1f37c}'),
    ('\u{1f37e}', '\u{1f393}'),
    ('\u{1f3a0}', '\u{1f3ca}'),
    ('\u{1f3cf}', '\u{1f3d3}'),
    ('\u{1f3e0}', '\u{1f3f0}'),
    ('\u{1f3f4}', '\u{1f3f4}'),
    ('\u{1f3f8}', '\u{1f43e}'),
    ('\u{1f440}', '\u{1f440}'),
    ('\u{1f442}', '\u{1f4fc}'),
    ('\u{1f4ff}', '\u{1f53d}'),
    ('\u{1f54b}', '\u{1f54e}'),
    ('\u{1f550}', '\u{1f567}'),
    ('\u{1f57a}', '\u{1f57a}'),
    ('\u{1f595}', '\u{1f596}'),
    ('\u{1f5a4}', '\u{1f5a4}'),
    ('\u{1f5fb}', '\u{1f64f}'),
    ('\u{1f680}', '\u{1f6c5}'),
    ('\u{1f6cc}', '\u{1f6cc}'),
    ('\u{1f6d0}', '\u{1f6d2}'),
    ('\u{1f6d5}', '\u{1f6df}'),
    ('\u{1f6eb}', '\u{1f6ec}'),
    ('\u{1f6f4}', '\u{1f6fc}'),
    ('\u{1f7e0}', '\u{1f7f0}'),
    ('\u{1f90c}', '\u{1f93a}'),
    ('\u{1f93c}', '\u{1f945}'),
    ('\u{1f947}', '\u{1f9ff}'),
    ('\u{1fa70}', '\u{1faff}'),
    ('\u{20000}', '\u{3fffd}'),
];

/// Terminal columns of a character: none for combining marks and invisible
/// format characters, two for wide ones.
fn char_width(ch: char) -> usize {
    let wide = WIDE
        .binary_search_by(|&(first, last)| {
            if last < ch {
                Ordering::Less
            } else if first > ch {
                Ordering::Greater
            } else {
                Ordering::Equal
            }
        })
        .is_ok();
    // Hangul vowels and finals join the preceding syllable. `escape_debug`
    // escapes grapheme extenders and format characters, but also spaces, private
    // use characters and halfwidth kana voicing marks, which do take a column.
    let joins = matches!(ch, '\u{1160}'..='\u{11ff}' | '\u{d7b0}'..='\u{d7ff}')
        || !ch.is_whitespace()
            && !matches!(ch, '\u{e000}'..='\u{f8ff}' | '\u{ff9e}' | '\u{ff9f}' | '\u{f0000}'..)
            && ch.escape_debug().nth(1) == Some('u');
    match (joins, wide) {
        (true, _) => 0,
        (false, true) => 2,
        (false, false) => 1,
    }
}

fn width(cell: &str) -> usize {
    cell.chars().map(char_width).sum()
}

fn table_cell(value: &str) -> String {
    let mut escaped = String::new();
    for ch in value.chars() {
        if ch.is_control() {
            escaped.extend(ch.escape_debug());
        } else {
            escaped.push(ch);
        }
    }
    escaped
}

fn grid(title: Option<&str>, header: Option<Vec<String>>, rows: Vec<Vec<String>>) -> Vec<String> {
    let title = title.map(table_cell);
    let escape = |row: Vec<String>| row.iter().map(|cell| table_cell(cell)).collect::<Vec<_>>();
    let header = header.map(escape);
    let rows = rows.into_iter().map(escape).collect::<Vec<_>>();
    let columns = header
        .as_ref()
        .map(Vec::len)
        .into_iter()
        .chain(rows.iter().map(Vec::len))
        .max()
        .unwrap_or(0)
        .max(1);
    let mut widths = vec![0; columns];
    for row in header.iter().chain(rows.iter()) {
        for (index, cell) in row.iter().enumerate() {
            widths[index] = widths[index].max(width(cell));
        }
    }
    let inner_width = widths.iter().sum::<usize>() + 3 * columns - 1;
    if let Some(title) = &title {
        widths[columns - 1] += width(title).saturating_sub(inner_width);
    }
    let border = format!(
        "+{}+",
        widths
            .iter()
            .map(|width| "-".repeat(width + 2))
            .collect::<Vec<_>>()
            .join("+")
    );
    let line = |row: &Vec<String>| {
        let cells: Vec<String> = widths
            .iter()
            .enumerate()
            .map(|(index, width)| {
                let cell = row.get(index).map(String::as_str).unwrap_or("");
                format!(" {cell}{} ", " ".repeat(width - self::width(cell)))
            })
            .collect();
        format!("|{}|", cells.join("|"))
    };
    let mut lines = Vec::new();
    if let Some(title) = title {
        let inner = border.len() - 2;
        let pad = inner - width(&title);
        lines.push(format!("+{}+", "-".repeat(inner)));
        lines.push(format!(
            "|{}{title}{}|",
            " ".repeat(pad / 2),
            " ".repeat(pad - pad / 2)
        ));
    }
    lines.push(border.clone());
    if let Some(header) = &header {
        lines.push(line(header));
        lines.push(border.clone());
    }
    for row in &rows {
        lines.push(line(row));
    }
    lines.push(border);
    lines
}

/// A list of objects becomes one table with a column per key; an object
/// becomes a key-value table followed by a table per nested value.
fn table(value: &Value, title: Option<&str>, lines: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            let rows: Vec<Vec<String>> = map
                .iter()
                .filter(|(_, value)| is_scalar(value))
                .map(|(key, value)| vec![key.clone(), scalar(value)])
                .collect();
            if !rows.is_empty() {
                lines.extend(grid(title, None, rows));
            }
            for (key, value) in map.iter().filter(|(_, value)| !is_scalar(value)) {
                table(value, Some(key), lines);
            }
        }
        Value::Array(items) if items.iter().all(|item| item.is_object()) => {
            let mut header: Vec<String> = Vec::new();
            for item in items {
                for key in item.as_object().into_iter().flat_map(|map| map.keys()) {
                    if !header.contains(key) {
                        header.push(key.clone());
                    }
                }
            }
            let rows = items
                .iter()
                .map(|item| {
                    header
                        .iter()
                        .map(|key| item.get(key).map(scalar).unwrap_or_default())
                        .collect()
                })
                .collect();
            let header = (!header.is_empty()).then_some(header);
            lines.extend(grid(title, header, rows));
        }
        Value::Array(items) => {
            let rows = items.iter().map(|item| vec![scalar(item)]).collect();
            lines.extend(grid(title, None, rows));
        }
        other => lines.extend(grid(title, None, vec![vec![scalar(other)]])),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn text_puts_scalars_on_one_line() {
        let value = json!({"SourceLanguageCode": null, "TargetLanguageCode": "en", "TranslatedText": "Hello"});
        assert_eq!(render(&value, OutputFormat::Text), "None\ten\tHello");
    }

    #[test]
    fn text_puts_each_list_item_on_its_own_line() {
        let value = json!({"Languages": [
            {"LanguageCode": "ja", "LanguageName": "Japanese"},
            {"LanguageCode": "en", "LanguageName": "English"},
        ]});
        assert_eq!(
            render(&value, OutputFormat::Text),
            "ja\tJapanese\nen\tEnglish"
        );
    }

    #[test]
    fn table_keeps_control_characters_inside_one_cell() {
        let value = json!({"Translation": "line 1\nline 2\r\t\u{1b}"});
        let table = render(&value, OutputFormat::Table);
        assert_eq!(table.lines().count(), 3);
        assert!(table.contains(r"line 1\nline 2\r\t\u{1b}"));
        assert!(!table.contains('\u{1b}'));
    }

    #[test]
    fn table_widens_the_grid_for_long_titles() {
        let table = render(
            &json!({"A longer heading": [{"X": "x"}]}),
            OutputFormat::Table,
        );
        assert_eq!(
            table,
            [
                "+----------------+",
                "|A longer heading|",
                "+----------------+",
                "| X              |",
                "+----------------+",
                "| x              |",
                "+----------------+",
            ]
            .join("\n")
        );
    }

    #[test]
    fn table_aligns_wide_and_combining_characters() {
        let table = render(
            &json!({"言語": [{"X": "A"}, {"X": "日本語"}, {"X": "e\u{301}"}]}),
            OutputFormat::Table,
        );
        assert_eq!(
            table,
            [
                "+--------+",
                "|  言語  |",
                "+--------+",
                "| X      |",
                "+--------+",
                "| A      |",
                "| 日本語 |",
                "| e\u{301}      |",
                "+--------+",
            ]
            .join("\n")
        );
    }

    #[test]
    fn character_widths_follow_the_terminal() {
        for (text, columns) in [
            ("\\\"'\u{a0}\u{e000}", 5),
            ("\u{ff8a}\u{ff9e}", 2),
            ("\u{3000}Ａ한", 6),
            ("\u{1112}\u{1161}\u{11ab}", 2),
            ("\u{e17}\u{e35}\u{e48}", 1),
            ("\u{200b}\u{200d}\u{feff}", 0),
            ("\u{1f600}\u{20000}", 4),
        ] {
            assert_eq!(width(text), columns, "{text:?}");
        }
        assert!(WIDE.is_sorted_by(|a, b| a.0 <= a.1 && a.1 < b.0));
    }

    #[test]
    fn table_has_a_column_per_key() {
        let value = json!({"Languages": [{"LanguageCode": "ja", "LanguageName": "Japanese"}]});
        assert_eq!(
            render(&value, OutputFormat::Table),
            [
                "+-----------------------------+",
                "|          Languages          |",
                "+--------------+--------------+",
                "| LanguageCode | LanguageName |",
                "+--------------+--------------+",
                "| ja           | Japanese     |",
                "+--------------+--------------+",
            ]
            .join("\n")
        );
    }
}
