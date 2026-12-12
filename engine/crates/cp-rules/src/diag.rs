//! Source spans and the errors the language reports about a rule file.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// A byte range in the source text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

impl Span {
    pub const fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }

    /// The smallest span covering both.
    pub fn to(self, other: Self) -> Self {
        Self::new(self.start.min(other.start), self.end.max(other.end))
    }
}

/// Where a diagnostic points, in the units editors use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SourceRange {
    /// Start, in UTF-16 code units from the start of the text (what JavaScript
    /// strings and CodeMirror count).
    pub from: u32,
    /// End (exclusive), in UTF-16 code units.
    pub to: u32,
    /// 1-based line of the start.
    pub line: u32,
    /// 1-based column of the start, in characters.
    pub column: u32,
}

impl SourceRange {
    pub fn of(source: &str, span: Span) -> Self {
        let clamp = |i: usize| {
            let mut i = i.min(source.len());
            while !source.is_char_boundary(i) {
                i -= 1;
            }
            i
        };
        let (start, end) = (clamp(span.start), clamp(span.end.max(span.start)));
        let utf16 = |s: &str| u32::try_from(s.encode_utf16().count()).unwrap_or(u32::MAX);
        let before = &source[..start];
        let line_start = before.rfind('\n').map_or(0, |i| i + 1);
        Self {
            from: utf16(before),
            to: utf16(&source[..end]),
            line: u32::try_from(before.matches('\n').count() + 1).unwrap_or(u32::MAX),
            column: u32::try_from(source[line_start..start].chars().count() + 1)
                .unwrap_or(u32::MAX),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    /// The rule cannot run.
    Error,
    /// The rule runs, but probably not as meant.
    Warning,
}

/// A problem in a rule file, with where it is and, when possible, how to fix it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Diagnostic {
    pub level: Level,
    pub message: String,
    /// A suggestion, such as "did you mean `hospital`?".
    pub help: Option<String>,
    pub range: SourceRange,
}

/// A diagnostic before its span is turned into editor coordinates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub level: Level,
    pub message: String,
    pub help: Option<String>,
    pub span: Span,
}

impl Problem {
    pub fn error(span: Span, message: impl Into<String>) -> Self {
        Self {
            level: Level::Error,
            message: message.into(),
            help: None,
            span,
        }
    }

    pub fn warning(span: Span, message: impl Into<String>) -> Self {
        Self {
            level: Level::Warning,
            ..Self::error(span, message)
        }
    }

    pub fn with_help(mut self, help: impl Into<String>) -> Self {
        self.help = Some(help.into());
        self
    }

    pub fn into_diagnostic(self, source: &str) -> Diagnostic {
        Diagnostic {
            level: self.level,
            message: self.message,
            help: self.help,
            range: SourceRange::of(source, self.span),
        }
    }
}

/// The closest of `candidates` to `word`, if it is a plausible typo.
pub fn did_you_mean<'a>(
    word: &str,
    candidates: impl IntoIterator<Item = &'a str>,
) -> Option<&'a str> {
    let limit = match word.chars().count() {
        0..=3 => 1,
        4..=7 => 2,
        _ => 3,
    };
    candidates
        .into_iter()
        .map(|c| (edit_distance(word, c), c))
        .filter(|&(d, _)| d <= limit)
        .min()
        .map(|(_, c)| c)
}

/// Levenshtein distance, counting characters.
fn edit_distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, &cb) in b.iter().enumerate() {
            let above = row[j + 1];
            row[j + 1] = (above + 1)
                .min(row[j] + 1)
                .min(diagonal + usize::from(ca != cb));
            diagonal = above;
        }
    }
    row[b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges_count_utf16_units_and_lines() {
        let source = "rule a \"Ünïcode — 😀\"\n  every zone";
        let at = source.find("every").unwrap();
        let range = SourceRange::of(source, Span::new(at, at + 5));
        assert_eq!(range.line, 2);
        assert_eq!(range.column, 3);
        let js_offset = source[..at].encode_utf16().count() as u32;
        assert_eq!((range.from, range.to), (js_offset, js_offset + 5));
    }

    #[test]
    fn ranges_survive_bad_offsets() {
        let range = SourceRange::of("é", Span::new(1, 99));
        assert_eq!((range.from, range.to), (0, 1));
    }

    #[test]
    fn suggests_near_misses_only() {
        let kinds = ["hospital", "school", "fire_station", "park"];
        assert_eq!(did_you_mean("hospitl", kinds), Some("hospital"));
        assert_eq!(did_you_mean("fire", kinds), None);
        assert_eq!(did_you_mean("prak", kinds), Some("park"));
        assert_eq!(did_you_mean("road", kinds), None);
        assert_eq!(did_you_mean("parc", kinds), Some("park"));
    }
}
