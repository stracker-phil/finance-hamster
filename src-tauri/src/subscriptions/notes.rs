//! A subscription's notes as pieces of text and web links; a link opens in the browser, Hamster loads nothing.

use serde::Serialize;
use ts_rs::TS;

use super::Book;
use crate::error::{AppError, AppResult};
use crate::platform::browser::web_url;
use crate::tr;

#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct NotePiece {
    pub text: String,
    /// An `http` or `https` address, opened by `subscription_open_link`.
    pub link: bool,
}

/// Trailing characters that end a sentence rather than an address.
const TRAILING: &[char] = &['.', ',', ';', ':', '!', '?', ')', ']', '}', '>', '"', '\''];

/// The byte range of the `http(s)` address in a whitespace-free word, without surrounding punctuation.
fn link_in(word: &str) -> Option<(usize, usize)> {
    let start = word.find("https://").or_else(|| word.find("http://"))?;
    if word[..start].chars().any(char::is_alphanumeric) {
        return None;
    }
    let end = start + word[start..].trim_end_matches(TRAILING).len();
    web_url(&word[start..end]).then_some((start, end))
}

fn spans(text: &str) -> Vec<(usize, usize)> {
    let mut words = Vec::new();
    let mut word_start = None;
    for (i, c) in text.char_indices() {
        match (c.is_whitespace(), word_start) {
            (true, Some(start)) => {
                words.push((start, i));
                word_start = None;
            }
            (false, None) => word_start = Some(i),
            _ => {}
        }
    }
    words.extend(word_start.map(|start| (start, text.len())));
    words
        .into_iter()
        .filter_map(|(start, end)| {
            link_in(&text[start..end]).map(|(from, to)| (start + from, start + to))
        })
        .collect()
}

pub fn links(text: &str) -> Vec<&str> {
    spans(text)
        .into_iter()
        .map(|(from, to)| &text[from..to])
        .collect()
}

/// `url` when it is one of the links in subscription `id`'s notes, the only addresses Hamster opens for it.
pub fn link_of<'a>(book: &Book, id: &str, url: &'a str) -> AppResult<&'a str> {
    let sub = book
        .find(id)
        .ok_or_else(|| AppError::NotFound(tr!("No subscription {id}", "Kein Abo {id}")))?;
    if links(&sub.notes).contains(&url) {
        Ok(url)
    } else {
        Err(AppError::NotFound(tr!(
            "No link {url} in its notes",
            "Kein Link {url} in seinen Notizen"
        )))
    }
}

/// `text` cut into plain pieces and links; together they are the whole text.
pub fn pieces(text: &str) -> Vec<NotePiece> {
    let mut pieces = Vec::new();
    let mut at = 0;
    let piece = |text: &str, link| NotePiece {
        text: text.to_string(),
        link,
    };
    for (from, to) in spans(text) {
        if from > at {
            pieces.push(piece(&text[at..from], false));
        }
        pieces.push(piece(&text[from..to], true));
        at = to;
    }
    if at < text.len() {
        pieces.push(piece(&text[at..], false));
    }
    pieces
}

#[cfg(test)]
mod tests {
    use super::super::store::{Reminder, SubscriptionRow};
    use crate::error::ErrorKind;
    use super::*;
    use serde_json::json;

    fn piece(text: &str, link: bool) -> NotePiece {
        NotePiece {
            text: text.into(),
            link,
        }
    }

    #[test]
    fn https_and_http_addresses_are_links() {
        let text = "Plans at https://example.com/plans and old at http://example.com/old";

        assert_eq!(
            links(text),
            ["https://example.com/plans", "http://example.com/old"]
        );
    }

    #[test]
    fn trailing_punctuation_is_not_part_of_the_link() {
        for (text, expected) in [
            ("See https://example.com/x.", "https://example.com/x"),
            ("See https://example.com/x, then", "https://example.com/x"),
            ("(see https://example.com/x)", "https://example.com/x"),
            ("(https://example.com/x)", "https://example.com/x"),
            ("Is it https://example.com/x?", "https://example.com/x"),
            (
                "https://example.com/a?b=1&c=2",
                "https://example.com/a?b=1&c=2",
            ),
        ] {
            assert_eq!(links(text), [expected], "{text}");
        }
    }

    #[test]
    fn a_word_that_only_contains_a_scheme_is_no_link() {
        for text in [
            "xhttps://example.com",
            "https://",
            "http://.",
            "visit https:// soon",
            "plain words",
            "",
        ] {
            assert_eq!(links(text), Vec::<&str>::new(), "{text:?}");
        }
    }

    #[test]
    fn a_word_with_another_scheme_is_no_link() {
        for text in [
            "file:///demo/x.pdf",
            "ftp://example.com",
            "See file:///demo/x.pdf or ftp://example.com.",
        ] {
            assert_eq!(links(text), Vec::<&str>::new(), "{text:?}");
            assert_eq!(pieces(text), [piece(text, false)], "{text:?}");
        }
    }

    fn book_with_notes(notes: &str) -> Book {
        Book {
            subscriptions: vec![SubscriptionRow {
                id: "sub-1".into(),
                name: "Streamflix".into(),
                tone: 0,
                category: "Video".into(),
                ended_on: None,
                reminder: Reminder::Off,
                item_key: None,
                match_text: String::new(),
                exact_only: false,
                notes: notes.into(),
                created_at: 0,
            }],
            plans: Vec::new(),
            charges: Default::default(),
        }
    }

    #[test]
    fn only_a_web_link_from_the_notes_may_be_opened() {
        let book = book_with_notes(
            "Cancel at https://example.com/cancel, old file:///demo/x.pdf, ftp://example.com",
        );

        assert_eq!(
            link_of(&book, "sub-1", "https://example.com/cancel").unwrap(),
            "https://example.com/cancel"
        );
        for url in [
            "file:///demo/x.pdf",
            "ftp://example.com",
            "https://example.com/other",
        ] {
            let err = link_of(&book, "sub-1", url).unwrap_err();
            assert_eq!(err.kind(), ErrorKind::NotFound, "{url}");
        }
    }

    #[test]
    fn a_link_of_an_unknown_subscription_is_not_found() {
        let book = book_with_notes("https://example.com/cancel");

        let err = link_of(&book, "sub-2", "https://example.com/cancel").unwrap_err();

        assert_eq!(err.kind(), ErrorKind::NotFound);
    }

    #[test]
    fn text_without_links_is_one_plain_piece() {
        assert_eq!(
            pieces("Cancel in the app"),
            [piece("Cancel in the app", false)]
        );
    }

    #[test]
    fn empty_text_has_no_pieces() {
        assert_eq!(pieces(""), Vec::<NotePiece>::new());
    }

    #[test]
    fn a_link_splits_the_text_into_plain_pieces_around_it() {
        assert_eq!(
            pieces("Cancel at https://example.com/cancel, then wait."),
            [
                piece("Cancel at ", false),
                piece("https://example.com/cancel", true),
                piece(", then wait.", false),
            ]
        );
    }

    #[test]
    fn a_link_in_parentheses_keeps_the_brackets_in_the_plain_pieces() {
        assert_eq!(
            pieces("Invoices (https://example.com/x) monthly"),
            [
                piece("Invoices (", false),
                piece("https://example.com/x", true),
                piece(") monthly", false),
            ]
        );
    }

    #[test]
    fn plain_pieces_keep_their_newlines() {
        assert_eq!(
            pieces("Paid by the family card.\nSee https://example.com/a.\nThen call."),
            [
                piece("Paid by the family card.\nSee ", false),
                piece("https://example.com/a", true),
                piece(".\nThen call.", false),
            ]
        );
    }

    #[test]
    fn the_pieces_together_are_the_whole_text() {
        for text in [
            "",
            "Just words",
            "https://example.com",
            "(https://example.com/x), http://example.com/y.\n  indented https://",
            "xhttps://example.com and https://example.com/z!",
            "ümlaut https://example.com/ä end",
        ] {
            let joined: String = pieces(text).iter().map(|p| p.text.as_str()).collect();
            assert_eq!(joined, text, "{text:?}");
        }
    }

    #[test]
    fn a_piece_travels_with_camel_case_names() {
        assert_eq!(
            serde_json::to_value(piece("https://example.com", true)).unwrap(),
            json!({ "text": "https://example.com", "link": true })
        );
    }
}
