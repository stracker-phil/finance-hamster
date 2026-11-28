//! Text widths in the standard fonts, from their published Adobe metrics, so the writer can align and shorten
//! text without a font engine.

use super::write::Font;

/// Widths in 1/1000 em of the printable ASCII characters from space to `~`.
const HELVETICA: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556,
    556, 556, 556, 556, 556, 556, 556, 278, 278, 584, 584, 584, 556, 1015, 667, 667, 722, 722, 667,
    611, 778, 722, 278, 500, 667, 556, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667,
    667, 611, 278, 278, 278, 469, 556, 333, 556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500,
    222, 833, 556, 556, 556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584,
];

const HELVETICA_BOLD: [u16; 95] = [
    278, 333, 474, 556, 556, 889, 722, 238, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556,
    556, 556, 556, 556, 556, 556, 556, 333, 333, 584, 584, 584, 611, 975, 722, 722, 722, 722, 667,
    611, 778, 722, 278, 556, 722, 611, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667,
    667, 611, 333, 278, 333, 584, 556, 333, 556, 611, 556, 611, 556, 333, 611, 611, 278, 278, 556,
    278, 889, 611, 611, 611, 611, 389, 556, 333, 611, 556, 778, 556, 556, 500, 389, 280, 389, 584,
];

/// The ASCII character a letter outside ASCII is as wide as, for the ones German text uses.
fn base_of(c: char) -> Option<char> {
    Some(match c {
        'ä' | 'á' | 'à' | 'â' => 'a',
        'ö' | 'ó' | 'ò' | 'ô' => 'o',
        'ü' | 'ú' | 'ù' | 'û' => 'u',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'Ä' => 'A',
        'Ö' => 'O',
        'Ü' => 'U',
        'É' => 'E',
        '·' | '\u{a0}' => ' ',
        '–' | '€' => '0',
        _ => return None,
    })
}

fn units(table: &[u16; 95], c: char) -> u16 {
    match c {
        'ß' => 611,
        '…' => 1000,
        '—' => 1000,
        _ => {
            let c = base_of(c).unwrap_or(c);
            let index = (c as u32).wrapping_sub(' ' as u32) as usize;
            table.get(index).copied().unwrap_or(556)
        }
    }
}

/// How wide `text` is in points at `size`.
pub fn width(font: Font, size: f32, text: &str) -> f32 {
    let total: u32 = match font {
        Font::Courier | Font::CourierBold => text.chars().count() as u32 * 600,
        // An oblique face is as wide as its upright one.
        Font::Helvetica | Font::HelveticaOblique => {
            text.chars().map(|c| u32::from(units(&HELVETICA, c))).sum()
        }
        Font::HelveticaBold | Font::HelveticaBoldOblique => text
            .chars()
            .map(|c| u32::from(units(&HELVETICA_BOLD, c)))
            .sum(),
    };
    total as f32 * size / 1000.0
}

/// `text` as it fits in `max` points: whole, or cut with "…".
pub fn fit(font: Font, size: f32, text: &str, max: f32) -> String {
    if width(font, size, text) <= max {
        return text.to_string();
    }
    let room = max - width(font, size, "…");
    let mut kept = String::new();
    for c in text.chars() {
        let mut next = kept.clone();
        next.push(c);
        if width(font, size, &next) > room {
            break;
        }
        kept = next;
    }
    format!("{}…", kept.trim_end())
}

/// `text` broken into lines of at most `max` points, its own line breaks kept and blank lines dropped; past
/// `most` lines the last one kept ends in "…". A word wider than a line is cut to fit.
pub fn wrap(font: Font, size: f32, text: &str, max: f32, most: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for paragraph in text.lines() {
        let mut line = String::new();
        for word in paragraph.split_whitespace() {
            let joined = if line.is_empty() {
                word.to_string()
            } else {
                format!("{line} {word}")
            };
            if width(font, size, &joined) <= max {
                line = joined;
            } else {
                if !line.is_empty() {
                    lines.push(line);
                }
                line = fit(font, size, word, max);
            }
        }
        if !line.is_empty() {
            lines.push(line);
        }
    }
    if lines.len() > most {
        lines.truncate(most);
        if let Some(last) = lines.last_mut() {
            *last = fit(font, size, &format!("{last} …"), max);
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn courier_is_six_tenths_of_an_em_per_character() {
        for (font, text, expected) in [
            (Font::Courier, "abc", 18.0),
            (Font::CourierBold, "abc", 18.0),
            (Font::Courier, "", 0.0),
            (Font::Courier, "Wi ä", 24.0),
        ] {
            assert_eq!(width(font, 10.0, text), expected, "{font:?} {text:?}");
        }
    }

    #[test]
    fn a_width_scales_with_the_font_size() {
        assert_eq!(width(Font::Courier, 20.0, "abc"), 36.0);
        assert_eq!(width(Font::Helvetica, 10.0, "il"), 4.44);
    }

    #[test]
    fn helvetica_letters_differ_in_width() {
        assert!(width(Font::Helvetica, 10.0, "Wi") > width(Font::Helvetica, 10.0, "il"));
    }

    #[test]
    fn bold_helvetica_is_wider_than_regular_for_the_same_text() {
        assert!(
            width(Font::HelveticaBold, 10.0, "Summe Werbungskosten")
                > width(Font::Helvetica, 10.0, "Summe Werbungskosten")
        );
    }

    #[test]
    fn umlauts_are_as_wide_as_their_base_letter() {
        assert_eq!(
            width(Font::Helvetica, 10.0, "Müller"),
            width(Font::Helvetica, 10.0, "Muller")
        );
    }

    #[test]
    fn a_text_that_fits_stays_whole() {
        assert_eq!(fit(Font::Courier, 10.0, "abcde", 30.0), "abcde");
        assert_eq!(fit(Font::Helvetica, 10.0, "Bücher", 200.0), "Bücher");
    }

    #[test]
    fn a_text_that_is_too_long_is_cut_to_fit_with_an_ellipsis() {
        assert_eq!(fit(Font::Courier, 10.0, "abcdefghij", 30.0), "abcd…");
    }

    #[test]
    fn the_cut_does_not_leave_a_space_before_the_ellipsis() {
        assert_eq!(fit(Font::Courier, 10.0, "abc defgh", 30.0), "abc…");
    }

    #[test]
    fn wrap_breaks_a_text_into_lines_that_fit() {
        let lines = wrap(Font::Courier, 10.0, "aaa bbb ccc ddd", 42.0, 10);

        assert_eq!(lines, ["aaa bbb", "ccc ddd"]);
    }

    #[test]
    fn wrap_breaks_at_every_width_without_exceeding_it() {
        let text = "Fachbuch über die Einkommensteuer für Selbständige";
        let lines = wrap(Font::Helvetica, 8.0, text, 100.0, 10);

        assert!(lines.len() > 1, "{lines:?}");
        assert_eq!(lines.join(" "), text);
        for line in &lines {
            assert!(width(Font::Helvetica, 8.0, line) <= 100.0, "{line}");
        }
    }

    #[test]
    fn wrap_keeps_the_text_own_line_breaks_and_drops_blank_lines() {
        assert_eq!(
            wrap(Font::Courier, 10.0, "ab cd\nef", 60.0, 10),
            ["ab cd", "ef"]
        );
        assert_eq!(
            wrap(Font::Courier, 10.0, "ab\n\n   \ncd\n", 60.0, 10),
            ["ab", "cd"]
        );
        assert!(wrap(Font::Courier, 10.0, "", 60.0, 10).is_empty());
        assert!(wrap(Font::Courier, 10.0, " \n ", 60.0, 10).is_empty());
    }

    #[test]
    fn wrap_ends_the_last_kept_line_in_an_ellipsis_past_the_most_lines() {
        let text = "aaa bbb ccc ddd eee fff";

        assert_eq!(
            wrap(Font::Courier, 10.0, text, 42.0, 2),
            ["aaa bbb", "ccc dd…"]
        );
        assert_eq!(
            wrap(Font::Courier, 10.0, text, 42.0, 3),
            ["aaa bbb", "ccc ddd", "eee fff"]
        );
    }

    #[test]
    fn wrap_cuts_a_word_wider_than_a_line() {
        assert_eq!(
            wrap(Font::Courier, 10.0, "ab abcdefghij", 30.0, 10),
            ["ab", "abcd…"]
        );
    }

    #[test]
    fn a_cut_helvetica_text_is_a_prefix_that_fits_in_the_width() {
        let text = "Fachbuch über die Einkommensteuer für Selbständige";
        let cut = fit(Font::Helvetica, 8.5, text, 120.0);

        let kept = cut.strip_suffix('…').expect("ends with an ellipsis");
        assert!(text.starts_with(kept), "{cut}");
        assert!(width(Font::Helvetica, 8.5, &cut) <= 120.0, "{cut}");
        assert!(kept.len() > 5, "{cut}");
    }
}
