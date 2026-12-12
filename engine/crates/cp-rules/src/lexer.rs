//! Splits rule source into tokens. Never fails: unknown characters become
//! problems and are skipped, so the parser always sees a complete stream.

use crate::diag::{Problem, Span};

#[derive(Debug, Clone, PartialEq)]
pub enum Tok {
    /// A word: a keyword, attribute, name or enum value. Lower-cased letters,
    /// digits and underscores, starting with a letter.
    Word(String),
    /// A number as written, so percentages can be read exactly.
    Number(String),
    /// A double-quoted string, without its quotes.
    Text(String),
    Percent,
    LParen,
    RParen,
    Plus,
    Minus,
    Star,
    Slash,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    Eof,
}

impl Tok {
    pub fn describe(&self) -> String {
        match self {
            Self::Word(w) => format!("`{w}`"),
            Self::Number(n) => format!("the number {n}"),
            Self::Text(_) => "a quoted title".into(),
            Self::Eof => "the end of the file".into(),
            other => format!("`{}`", other.symbol()),
        }
    }

    fn symbol(&self) -> &'static str {
        match self {
            Self::Percent => "%",
            Self::LParen => "(",
            Self::RParen => ")",
            Self::Plus => "+",
            Self::Minus => "-",
            Self::Star => "*",
            Self::Slash => "/",
            Self::Eq => "=",
            Self::Ne => "!=",
            Self::Lt => "<",
            Self::Le => "<=",
            Self::Gt => ">",
            Self::Ge => ">=",
            _ => "?",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    pub tok: Tok,
    pub span: Span,
}

pub fn lex(source: &str, problems: &mut Vec<Problem>) -> Vec<Token> {
    let bytes = source.as_bytes();
    let mut tokens = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i];
        let start = i;
        let single = |tok: Tok| (tok, start + 1);
        let (tok, end) = match c {
            b' ' | b'\t' | b'\r' | b'\n' => {
                i += 1;
                continue;
            }
            b'#' => {
                while i < bytes.len() && bytes[i] != b'\n' {
                    i += 1;
                }
                continue;
            }
            b'a'..=b'z' | b'A'..=b'Z' | b'_' => {
                let mut j = i;
                while j < bytes.len() && (bytes[j].is_ascii_alphanumeric() || bytes[j] == b'_') {
                    j += 1;
                }
                let word = &source[i..j];
                if word.bytes().any(|b| b.is_ascii_uppercase()) {
                    problems.push(
                        Problem::warning(
                            Span::new(i, j),
                            format!("`{word}` is read as `{}`", word.to_ascii_lowercase()),
                        )
                        .with_help("the language is lower case"),
                    );
                }
                (Tok::Word(word.to_ascii_lowercase()), j)
            }
            b'0'..=b'9' => {
                let mut j = i;
                while j < bytes.len() && bytes[j].is_ascii_digit() {
                    j += 1;
                }
                if j + 1 < bytes.len() && bytes[j] == b'.' && bytes[j + 1].is_ascii_digit() {
                    j += 1;
                    while j < bytes.len() && bytes[j].is_ascii_digit() {
                        j += 1;
                    }
                }
                (Tok::Number(source[i..j].to_string()), j)
            }
            b'"' => {
                let mut j = i + 1;
                while j < bytes.len() && bytes[j] != b'"' && bytes[j] != b'\n' {
                    j += 1;
                }
                if j < bytes.len() && bytes[j] == b'"' {
                    (Tok::Text(source[i + 1..j].to_string()), j + 1)
                } else {
                    problems.push(
                        Problem::error(Span::new(i, j), "this title has no closing quote")
                            .with_help("end it with `\"` on the same line"),
                    );
                    (Tok::Text(source[i + 1..j].to_string()), j)
                }
            }
            b'%' => single(Tok::Percent),
            b'(' => single(Tok::LParen),
            b')' => single(Tok::RParen),
            b'+' => single(Tok::Plus),
            b'-' => single(Tok::Minus),
            b'*' => single(Tok::Star),
            b'/' => single(Tok::Slash),
            b'=' if bytes.get(i + 1) == Some(&b'=') => (Tok::Eq, i + 2),
            b'=' => single(Tok::Eq),
            b'!' if bytes.get(i + 1) == Some(&b'=') => (Tok::Ne, i + 2),
            b'<' if bytes.get(i + 1) == Some(&b'=') => (Tok::Le, i + 2),
            b'<' => single(Tok::Lt),
            b'>' if bytes.get(i + 1) == Some(&b'=') => (Tok::Ge, i + 2),
            b'>' => single(Tok::Gt),
            _ => {
                // Skip one whole character, however many bytes it takes.
                let ch = source[i..].chars().next().unwrap_or('?');
                let end = i + ch.len_utf8();
                let help = match ch {
                    '≤' => Some("write `<=`"),
                    '≥' => Some("write `>=`"),
                    '≠' => Some("write `!=`"),
                    '×' => Some("write `*`"),
                    '“' | '”' => Some("use straight quotes `\"`"),
                    _ => None,
                };
                let problem =
                    Problem::error(Span::new(i, end), format!("unexpected character `{ch}`"));
                problems.push(match help {
                    Some(h) => problem.with_help(h),
                    None => problem,
                });
                i = end;
                continue;
            }
        };
        tokens.push(Token {
            tok,
            span: Span::new(start, end),
        });
        i = end;
    }
    tokens.push(Token {
        tok: Tok::Eof,
        span: Span::new(source.len(), source.len()),
    });
    tokens
}

#[cfg(test)]
mod tests {
    use super::*;

    fn toks(source: &str) -> (Vec<Tok>, Vec<Problem>) {
        let mut problems = Vec::new();
        let tokens = lex(source, &mut problems)
            .into_iter()
            .map(|t| t.tok)
            .collect();
        (tokens, problems)
    }

    #[test]
    fn reads_words_numbers_and_operators() {
        let (t, p) = toks("peak_load <= 0.9 * capacity # comment\n95%");
        assert!(p.is_empty());
        assert_eq!(
            t,
            vec![
                Tok::Word("peak_load".into()),
                Tok::Le,
                Tok::Number("0.9".into()),
                Tok::Star,
                Tok::Word("capacity".into()),
                Tok::Number("95".into()),
                Tok::Percent,
                Tok::Eof
            ]
        );
    }

    #[test]
    fn reports_and_skips_strange_characters() {
        let (t, p) = toks("a ≤ b");
        assert_eq!(
            t,
            vec![Tok::Word("a".into()), Tok::Word("b".into()), Tok::Eof]
        );
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].help.as_deref(), Some("write `<=`"));
        assert_eq!(p[0].span, Span::new(2, 5));
    }

    #[test]
    fn unclosed_titles_end_at_the_line() {
        let (t, p) = toks("\"Every home\nevery");
        assert_eq!(t[0], Tok::Text("Every home".into()));
        assert_eq!(t[1], Tok::Word("every".into()));
        assert_eq!(p.len(), 1);
    }
}
