use std::ops::{Add, AddAssign};

use crate::language::Language;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct LineCounts {
    pub blank: u64,
    pub comment: u64,
    pub code: u64,
}

impl LineCounts {
    pub fn total(&self) -> u64 {
        self.blank + self.comment + self.code
    }
}

impl Add for LineCounts {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self {
            blank: self.blank + other.blank,
            comment: self.comment + other.comment,
            code: self.code + other.code,
        }
    }
}

impl AddAssign for LineCounts {
    fn add_assign(&mut self, other: Self) {
        *self = *self + other;
    }
}

enum LineKind {
    Blank,
    Comment,
    Code,
}

pub fn count(source: &str, language: &Language) -> LineCounts {
    let mut counts = LineCounts::default();
    let mut open_block: Option<&str> = None;
    for line in source.lines() {
        match classify(line.trim(), language, &mut open_block) {
            LineKind::Blank => counts.blank += 1,
            LineKind::Comment => counts.comment += 1,
            LineKind::Code => counts.code += 1,
        }
    }
    counts
}

fn classify<'a>(line: &str, language: &'a Language, open_block: &mut Option<&'a str>) -> LineKind {
    if line.is_empty() {
        return LineKind::Blank;
    }
    let mut has_code = false;
    let mut has_comment = false;
    let mut rest = line;
    loop {
        if let Some(end) = *open_block {
            has_comment = true;
            match rest.find(end) {
                Some(position) => {
                    rest = &rest[position + end.len()..];
                    *open_block = None;
                }
                None => break,
            }
        }
        rest = rest.trim_start();
        if rest.is_empty() {
            break;
        }
        if language.line_comments.iter().any(|marker| rest.starts_with(marker)) {
            has_comment = true;
            break;
        }
        if let Some((start, end)) = language
            .block_comments
            .iter()
            .find(|(start, _)| rest.starts_with(start))
        {
            rest = &rest[start.len()..];
            *open_block = Some(end);
            continue;
        }
        if let Some(quote) = language.quotes.iter().find(|quote| rest.starts_with(*quote)) {
            has_code = true;
            rest = skip_string(&rest[quote.len()..], quote);
            continue;
        }
        has_code = true;
        let mut chars = rest.chars();
        chars.next();
        rest = chars.as_str();
    }
    if has_code {
        LineKind::Code
    } else if has_comment {
        LineKind::Comment
    } else {
        LineKind::Blank
    }
}

fn skip_string<'s>(text: &'s str, quote: &str) -> &'s str {
    let mut escaped = false;
    for (index, character) in text.char_indices() {
        if escaped {
            escaped = false;
        } else if character == '\\' {
            escaped = true;
        } else if text[index..].starts_with(quote) {
            return &text[index + quote.len()..];
        }
    }
    ""
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::language::{HTML, PYTHON, RUST};

    fn counts(blank: u64, comment: u64, code: u64) -> LineCounts {
        LineCounts { blank, comment, code }
    }

    #[test]
    fn separates_blank_comment_and_code_lines() {
        let source = "// header\n\nfn main() {\n    println!(\"hi\");\n}\n";
        assert_eq!(count(source, &RUST), counts(1, 1, 3));
    }

    #[test]
    fn line_with_code_and_trailing_comment_counts_as_code() {
        assert_eq!(count("let x = 1; // one", &RUST), counts(0, 0, 1));
    }

    #[test]
    fn multi_line_block_comment_counts_every_line_as_comment() {
        let source = "/* a\n * b\n */\nlet x = 1;";
        assert_eq!(count(source, &RUST), counts(0, 3, 1));
    }

    #[test]
    fn code_after_block_comment_closes_counts_as_code() {
        let source = "/* a\n */ let x = 1;";
        assert_eq!(count(source, &RUST), counts(0, 1, 1));
    }

    #[test]
    fn comment_markers_inside_strings_are_ignored() {
        let source = "let url = \"http://x/*\";\nlet y = 2;";
        assert_eq!(count(source, &RUST), counts(0, 0, 2));
    }

    #[test]
    fn escaped_quotes_do_not_end_strings() {
        let source = "let s = \"a\\\"/*\";\nlet y = 2;";
        assert_eq!(count(source, &RUST), counts(0, 0, 2));
    }

    #[test]
    fn python_docstrings_count_as_comments() {
        let source = "def f():\n    \"\"\"Doc\n    more\n    \"\"\"\n    return 1  # one\n";
        assert_eq!(count(source, &PYTHON), counts(0, 3, 2));
    }

    #[test]
    fn html_comments_are_recognized() {
        let source = "<!-- nav -->\n<div></div>\n";
        assert_eq!(count(source, &HTML), counts(0, 1, 1));
    }
}
