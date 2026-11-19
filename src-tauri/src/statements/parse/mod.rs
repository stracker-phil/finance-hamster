//! Statement text to `ParsedStatement`, one parser per bank layout (ADR 0018: the text is untrusted and only
//! ever read as text). A new layout adds an entry to `PARSERS`. A batch PDF holds several statements one after
//! another; `split` finds where each starts.

mod booking;
pub mod george;
pub mod model;

#[cfg(test)]
mod george_tests;
#[cfg(test)]
mod tests;

use std::ops::Range;

use model::ParsedStatement;

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ParseError {
    #[error("No known statement layout")]
    UnknownLayout,
    #[error("The statement has no {0}")]
    Missing(String),
    #[error("Can't read {0}")]
    Unreadable(String),
}

/// A bank layout: how to recognize and read it.
pub struct Parser {
    pub recognizes: fn(&[Vec<String>]) -> bool,
    /// Whether a page is the first of a statement.
    pub starts: fn(&[String]) -> bool,
    pub parse: fn(&[Vec<String>]) -> Result<ParsedStatement, ParseError>,
}

pub const PARSERS: &[Parser] = &[Parser {
    recognizes: george::recognizes,
    starts: george::starts,
    parse: george::parse,
}];

fn parser_for(pages: &[Vec<String>]) -> Option<&'static Parser> {
    PARSERS.iter().find(|p| (p.recognizes)(pages))
}

pub fn recognizes(pages: &[Vec<String>]) -> bool {
    parser_for(pages).is_some()
}

/// Reads the pages with the first parser that recognizes them.
pub fn parse(pages: &[Vec<String>]) -> Result<ParsedStatement, ParseError> {
    let parser = parser_for(pages).ok_or(ParseError::UnknownLayout)?;
    (parser.parse)(pages)
}

/// Each statement's pages: one range for a single statement or an unknown layout, one per statement for a batch.
pub fn split(pages: &[Vec<String>]) -> Vec<Range<usize>> {
    let starts = parser_for(pages).map(|p| p.starts);
    let firsts: Vec<usize> = std::iter::once(0)
        .chain((1..pages.len()).filter(|&i| starts.is_some_and(|starts| starts(&pages[i]))))
        .collect();
    let ends = firsts.iter().skip(1).copied().chain([pages.len()]);
    firsts
        .iter()
        .zip(ends)
        .map(|(&from, to)| from..to)
        .collect()
}

/// A printed amount in cents: `1.234,56`, `+2.850,00`, `-980,00`, `980,00-`.
pub fn amount(text: &str) -> Option<i64> {
    let (negative, digits) = match (text.strip_prefix('-'), text.strip_suffix('-')) {
        (Some(rest), None) | (None, Some(rest)) => (true, rest),
        _ => (false, text.strip_prefix('+').unwrap_or(text)),
    };
    let (whole, fraction) = digits.split_once(',')?;
    let groups: Vec<&str> = whole.split('.').collect();
    // Dots only group thousands; a misread like `12.34,56` is no amount.
    let grouped = (1..=3).contains(&groups[0].len()) && groups[1..].iter().all(|g| g.len() == 3);
    let whole = groups.concat();
    let valid = (groups.len() == 1 || grouped)
        && !whole.is_empty()
        && whole.chars().all(|c| c.is_ascii_digit())
        && fraction.len() == 2
        && fraction.chars().all(|c| c.is_ascii_digit());
    if !valid {
        return None;
    }
    let cents = whole.parse::<i64>().ok()?.checked_mul(100)? + fraction.parse::<i64>().ok()?;
    Some(if negative { -cents } else { cents })
}
