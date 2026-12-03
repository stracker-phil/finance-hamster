use objc2::rc::Retained;
use objc2_app_kit::NSBitmapImageRep;
use objc2_foundation::NSData;

use super::layout::{self, Glyph};
use super::write::{self, Font, Page, Run};
use super::{Footer, Label, Part, Pdf, bundle, page_mark, wrap_note};
use crate::error::AppError;
use crate::test_support::statements::{self, demo_month};
use crate::test_support::temp_config_dir;

fn run(text: &str) -> Run {
    Run {
        x: 50.0,
        y: 700.0,
        size: 12.0,
        font: Font::Courier,
        text: text.into(),
    }
}

fn page_of(text: &str) -> Page {
    vec![run(text)]
}

fn glyph(c: char, x: f64, y: f64) -> Glyph {
    Glyph {
        c,
        x,
        y,
        width: 5.0,
        height: 10.0,
    }
}

fn written(pages: &[Page]) -> String {
    String::from_utf8_lossy(&write::write(pages)).into_owned()
}

fn lines(strs: &[&str]) -> Vec<String> {
    strs.iter().map(|s| (*s).to_string()).collect()
}

fn demo_pdf() -> Pdf {
    Pdf::from_bytes(&demo_month(10, 2026, 10, 141_230).pdf()).expect("demo statement opens")
}

mod writer {
    use super::*;

    #[test]
    fn a_document_starts_with_the_pdf_header_and_ends_with_eof() {
        let bytes = write::write(&[page_of("Hallo")]);
        assert!(bytes.starts_with(b"%PDF-1.4\n"));
        assert!(bytes.ends_with(b"%%EOF\n"));
    }

    #[test]
    fn every_xref_offset_points_at_its_object() {
        let text = written(&[page_of("Eins"), page_of("Zwei")]);
        let table = &text[text.find("\nxref\n").expect("xref table") + 1..];
        let mut rows = table.lines().skip(1);
        let count: usize = rows
            .next()
            .and_then(|l| l.strip_prefix("0 "))
            .and_then(|n| n.parse().ok())
            .expect("xref count");
        assert_eq!(rows.next(), Some("0000000000 65535 f "));
        for number in 1..count {
            let row = rows.next().expect("xref row");
            let offset: usize = row[..10].parse().expect("offset digits");
            assert!(
                text[offset..].starts_with(&format!("{number} 0 obj\n")),
                "object {number}"
            );
        }
    }

    #[test]
    fn the_page_tree_counts_its_pages() {
        for pages in [0usize, 1, 3] {
            let input: Vec<Page> = (0..pages).map(|_| page_of("x")).collect();
            assert!(
                written(&input).contains(&format!("/Count {pages} >>")),
                "{pages} pages"
            );
        }
    }

    #[test]
    fn parentheses_and_backslashes_are_escaped_in_literals() {
        assert!(written(&[page_of("a(b)c\\d")]).contains("(a\\(b\\)c\\\\d) Tj"));
    }

    #[test]
    fn non_ascii_text_is_written_as_winansi_octal() {
        let text = written(&[page_of("é€x☃")]);
        assert!(text.contains("(\\351\\200x?) Tj"));
    }

    #[test]
    fn written_pages_open_in_pdfkit_with_their_page_count() {
        let bytes = write::write(&[page_of("Eins"), page_of("Zwei")]);
        assert_eq!(Pdf::from_bytes(&bytes).expect("opens").page_count(), 2);
    }

    #[test]
    fn written_text_reads_back_with_its_special_characters() {
        let bytes = write::write(&[page_of("Größe 12,50 €")]);
        let pdf = Pdf::from_bytes(&bytes).expect("opens");
        assert_eq!(
            pdf.text_pages().expect("text"),
            vec![lines(&["Größe 12,50 €"])]
        );
    }
}

mod layout_lines {
    use super::*;

    #[test]
    fn no_glyphs_make_no_lines() {
        assert_eq!(layout::lines(&[]), Vec::<String>::new());
    }

    #[test]
    fn whitespace_and_zero_width_glyphs_are_ignored() {
        let zero_width = Glyph {
            width: 0.0,
            ..glyph('Z', 10.0, 100.0)
        };
        let glyphs = [glyph(' ', 0.0, 100.0), zero_width, glyph('\n', 5.0, 100.0)];
        assert_eq!(layout::lines(&glyphs), Vec::<String>::new());
    }

    #[test]
    fn gaps_between_glyphs_become_spaces() {
        let glyphs = [glyph('A', 0.0, 100.0), glyph('B', 15.0, 100.0)];
        assert_eq!(layout::lines(&glyphs), lines(&["A  B"]));
    }

    #[test]
    fn a_glyph_sits_in_the_column_its_position_rounds_to() {
        let glyphs = [glyph('A', 0.0, 100.0), glyph('B', 11.0, 100.0)];
        assert_eq!(layout::lines(&glyphs), lines(&["A B"]));
    }

    #[test]
    fn glyphs_are_ordered_left_to_right_and_lines_top_to_bottom() {
        let glyphs = [
            glyph('d', 5.0, 50.0),
            glyph('b', 5.0, 100.0),
            glyph('c', 0.0, 50.0),
            glyph('a', 0.0, 100.0),
        ];
        assert_eq!(layout::lines(&glyphs), lines(&["ab", "cd"]));
    }

    #[test]
    fn baselines_within_a_quarter_of_the_glyph_height_share_a_line() {
        let near = [glyph('a', 0.0, 100.0), glyph('b', 5.0, 97.5)];
        assert_eq!(layout::lines(&near), lines(&["ab"]));
        let far = [glyph('a', 0.0, 100.0), glyph('b', 5.0, 97.0)];
        assert_eq!(layout::lines(&far), lines(&["a", " b"]));
    }

    #[test]
    fn tall_selection_boxes_do_not_interleave_lines_printed_close_together() {
        let sized = |c: char, x: f64, y: f64, width: f64| Glyph {
            c,
            x,
            y,
            width,
            height: 19.3,
        };
        let mut glyphs = Vec::new();
        for (i, c) in "Kontoauszug".chars().enumerate() {
            glyphs.push(sized(c, 319.7 + 6.0 * i as f64, 718.7, 6.0));
        }
        for (i, c) in "Account Statement".chars().enumerate() {
            glyphs.push(sized(c, 319.7 + 4.8 * i as f64, 709.7, 4.8));
        }
        let trimmed = layout::trim_margin(layout::lines(&glyphs));
        assert_eq!(trimmed, lines(&["Kontoauszug", "Account Statement"]));
    }

    #[test]
    fn wide_adjacent_glyphs_stay_one_word_on_a_page_of_narrow_text() {
        let sized = |c: char, x: f64, y: f64, width: f64| Glyph {
            c,
            x,
            y,
            width,
            height: 10.0,
        };
        let mut glyphs = Vec::new();
        for (i, c) in "768,10".chars().enumerate() {
            glyphs.push(sized(c, 60.0 + 6.0 * i as f64, 600.0, 6.0));
        }
        for (i, c) in "abcdefghij".chars().enumerate() {
            glyphs.push(sized(c, 4.0 * i as f64, 500.0, 4.0));
        }
        let expected = vec![
            format!("{}768,10", " ".repeat(15)),
            "abcdefghij".to_string(),
        ];
        assert_eq!(layout::lines(&glyphs), expected);
    }

    #[test]
    fn words_closer_than_one_column_still_get_a_space() {
        let glyphs = [glyph('a', 0.0, 100.0), glyph('b', 6.9, 100.0)];
        assert_eq!(layout::lines(&glyphs), lines(&["a b"]));
    }

    #[test]
    fn fixed_width_text_keeps_its_column_alignment() {
        let glyphs = [
            glyph('a', 0.0, 100.0),
            glyph('x', 300.0, 100.0),
            glyph('y', 305.0, 100.0),
        ];
        let expected = vec![format!("a{}xy", " ".repeat(59))];
        assert_eq!(layout::lines(&glyphs), expected);
    }

    #[test]
    fn indentation_from_the_page_edge_is_kept() {
        let glyphs = [glyph('a', 10.0, 100.0)];
        assert_eq!(layout::lines(&glyphs), lines(&["  a"]));
    }
}

mod layout_margin {
    use super::*;

    #[test]
    fn the_shared_left_margin_is_removed() {
        let trimmed = layout::trim_margin(lines(&["   ab", "     c", "   d"]));
        assert_eq!(trimmed, lines(&["ab", "  c", "d"]));
    }

    #[test]
    fn blank_lines_do_not_count_when_measuring_the_margin() {
        let trimmed = layout::trim_margin(lines(&["  ab", "", "    ", "  c"]));
        assert_eq!(trimmed, lines(&["ab", "", "", "c"]));
    }

    #[test]
    fn text_without_a_margin_is_unchanged() {
        let input = lines(&["ab", "  c"]);
        assert_eq!(layout::trim_margin(input.clone()), input);
    }

    #[test]
    fn no_lines_stay_no_lines() {
        assert_eq!(layout::trim_margin(Vec::new()), Vec::<String>::new());
    }
}

mod bundling {
    use super::*;

    fn document(text: &str, pages: usize) -> Vec<u8> {
        let pages: Vec<Page> = (1..=pages)
            .map(|n| page_of(&format!("{text} {n}")))
            .collect();
        write::write(&pages)
    }

    fn part(text: &str, pages: usize, label: Option<&str>) -> Part {
        Part {
            bytes: document(text, pages),
            label: label.map(|stamp| Label {
                stamp: stamp.into(),
                note: vec![],
                footer: None,
            }),
        }
    }

    fn noted_part(text: &str, pages: usize, stamp: &str, note: &[&str]) -> Part {
        Part {
            bytes: document(text, pages),
            label: Some(Label {
                stamp: stamp.into(),
                note: lines(note),
                footer: None,
            }),
        }
    }

    fn footed_part(
        text: &str,
        pages: usize,
        fields: &[(&str, &str)],
        first: usize,
        total: usize,
    ) -> Part {
        Part {
            bytes: document(text, pages),
            label: Some(Label {
                stamp: "A1 · Anlage".into(),
                note: vec![],
                footer: Some(Footer {
                    fields: fields
                        .iter()
                        .map(|(label, value)| ((*label).to_string(), (*value).to_string()))
                        .collect(),
                    first,
                    total,
                }),
            }),
        }
    }

    fn pieces(expected: &[(&str, bool)]) -> Vec<(String, bool)> {
        expected
            .iter()
            .map(|(text, muted)| ((*text).to_string(), *muted))
            .collect()
    }

    #[test]
    fn a_page_mark_without_fields_is_the_number_and_a_muted_total() {
        assert_eq!(
            page_mark(&[], 3, 9),
            pieces(&[("3", false), (" von 9", true)])
        );
    }

    #[test]
    fn a_page_mark_with_one_field_puts_its_muted_label_and_black_value_before_the_number() {
        assert_eq!(
            page_mark(&[("", "Max Muster")], 3, 9),
            pieces(&[
                ("Max Muster", false),
                (" · ", true),
                ("3", false),
                (" von 9", true),
            ])
        );
        assert_eq!(
            page_mark(&[("SV-Nr ", "1234 010180")], 1, 2),
            pieces(&[
                ("SV-Nr ", true),
                ("1234 010180", false),
                (" · ", true),
                ("1", false),
                (" von 2", true),
            ])
        );
    }

    #[test]
    fn a_page_mark_with_all_three_fields_separates_them_with_muted_dots() {
        let fields = [
            ("", "Max Muster"),
            ("Steuernr ", "00 000/0000"),
            ("SV-Nr ", "1234 010180"),
        ];
        assert_eq!(
            page_mark(&fields, 3, 9),
            pieces(&[
                ("Max Muster", false),
                (" · ", true),
                ("Steuernr ", true),
                ("00 000/0000", false),
                (" · ", true),
                ("SV-Nr ", true),
                ("1234 010180", false),
                (" · ", true),
                ("3", false),
                (" von 9", true),
            ])
        );
    }

    /// Each page's extracted text without any whitespace: redrawn pages extract with irregular spacing.
    fn page_texts(bytes: &[u8]) -> Vec<String> {
        Pdf::from_bytes(bytes)
            .expect("opens")
            .text_pages()
            .expect("text")
            .into_iter()
            .map(|page| squashed(&page.join(" ")))
            .collect()
    }

    fn squashed(text: &str) -> String {
        text.split_whitespace().collect()
    }

    #[test]
    fn a_footed_part_is_redrawn_without_annotations_and_keeps_its_page_count() {
        let footed = bundle(&[footed_part("Alpha", 3, &[], 4, 9)]).expect("bundle");

        assert_eq!(count(&footed, b"/Square"), 0);
        assert_eq!(count(&footed, b"/FreeText"), 0);
        assert_eq!(Pdf::count_of(&footed), Some(3));
    }

    #[test]
    fn a_footed_page_keeps_its_text_and_its_stamp() {
        let bytes = bundle(&[footed_part("Alpha", 2, &[], 4, 9)]).expect("bundle");

        let pages = page_texts(&bytes);
        assert_eq!(pages.len(), 2);
        for (n, page) in pages.iter().enumerate() {
            assert!(
                page.contains(&squashed(&format!("Alpha {}", n + 1))),
                "{page:?}"
            );
            assert!(page.contains(&squashed("A1 · Anlage")), "{page:?}");
        }
    }

    #[test]
    fn the_footer_of_each_page_carries_its_number_in_the_bundle() {
        let bytes = bundle(&[footed_part("Alpha", 2, &[], 3, 5)]).expect("bundle");

        let pages = page_texts(&bytes);
        assert!(pages[0].contains(&squashed("3 von 5")), "{:?}", pages[0]);
        assert!(pages[1].contains(&squashed("4 von 5")), "{:?}", pages[1]);
    }

    #[test]
    fn the_footer_names_the_owner_before_the_page_number() {
        let fields = [("", "Max Muster"), ("SV-Nr ", "1234 010180")];
        let bytes = bundle(&[footed_part("Alpha", 2, &fields, 1, 2)]).expect("bundle");

        let pages = page_texts(&bytes);
        for (page, number) in [(0, 1), (1, 2)] {
            let mark = squashed(&format!("Max Muster · SV-Nr 1234 010180 · {number} von 2"));
            assert!(pages[page].contains(&mark), "{mark}: {:?}", pages[page]);
        }
    }

    #[test]
    fn a_label_without_a_footer_adds_no_page_mark_and_keeps_its_annotations() {
        let bytes = bundle(&[part("Alpha", 2, Some("A1 · Anlage"))]).expect("bundle");

        assert!(page_texts(&bytes).iter().all(|page| !page.contains("von")));
        assert_eq!(count(&bytes, b"/FreeText"), 2 + 2);
    }

    /// A rendered page whose pixels are read by their distance in points from the page's bottom left.
    struct Rendered {
        bitmap: Retained<NSBitmapImageRep>,
        scale: f64,
    }

    impl Rendered {
        fn of(pdf: &Pdf, page: usize) -> Rendered {
            let png = pdf.page_png(page, f64::from(write::A4_WIDTH)).expect("png");
            let bitmap =
                NSBitmapImageRep::imageRepWithData(&NSData::with_bytes(&png)).expect("decodes");
            let scale = bitmap.pixelsWide() as f64 / f64::from(write::A4_WIDTH);
            Rendered { bitmap, scale }
        }

        /// The first colour sample (0 black, 255 white) of the pixel at `x`, `y` points from the bottom left.
        fn at(&self, x: f64, y: f64) -> u8 {
            let column = (x * self.scale) as isize;
            let row = ((f64::from(write::A4_HEIGHT) - y) * self.scale) as isize;
            assert!(column < self.bitmap.pixelsWide() && row < self.bitmap.pixelsHigh());
            let offset = row * self.bitmap.bytesPerRow()
                + column * self.bitmap.samplesPerPixel() * self.bitmap.bitsPerSample() / 8;
            // SAFETY: the offset is inside the bitmap, as asserted above.
            unsafe { *self.bitmap.bitmapData().offset(offset) }
        }
    }

    fn black_page_part(footer: Footer) -> Part {
        let black = write::Fill {
            x: 0.0,
            y: 0.0,
            width: write::A4_WIDTH,
            height: write::A4_HEIGHT,
            gray: 0.0,
        };
        Part {
            bytes: write::write_sheets(&[write::Sheet {
                fills: vec![black],
                ..write::Sheet::default()
            }]),
            label: Some(Label {
                stamp: "A1 · Anlage".into(),
                note: vec![],
                footer: Some(footer),
            }),
        }
    }

    #[test]
    fn the_page_mark_sits_on_white_cleared_to_the_right_and_bottom_edges_of_a_black_page() {
        let footer = Footer {
            fields: vec![(String::new(), "Max Muster".into())],
            first: 1,
            total: 1,
        };
        let bytes = bundle(&[black_page_part(footer)]).expect("bundle");
        let page = Rendered::of(&Pdf::from_bytes(&bytes).expect("opens"), 0);

        assert_eq!(page.at(297.0, 421.0), 0, "middle of the page");
        assert_eq!(page.at(585.0, 60.0), 0, "above the cleared band");
        assert_eq!(page.at(585.0, 34.0), 255, "above the mark, right of it");
        assert_eq!(page.at(592.0, 2.0), 255, "bottom right corner");
        assert_eq!(page.at(585.0, 1.0), 255, "below the mark");

        let start = (300..590)
            .map(f64::from)
            .find(|x| page.at(*x, 1.0) == 255)
            .expect("the band starts left of the right edge");
        assert!(start < 540.0, "the band starts at {start}");
        assert_eq!(page.at(start - 3.0, 1.0), 0, "left of the band");
        assert_eq!(
            page.at(start - 3.0, 34.0),
            0,
            "left of the band, at the mark's height"
        );
        for x in 0..5 {
            assert_eq!(
                page.at(start + f64::from(x), 27.0),
                255,
                "{x} points into the clearance before the mark's first piece"
            );
        }
    }

    fn count(haystack: &[u8], needle: &[u8]) -> usize {
        haystack
            .windows(needle.len())
            .filter(|w| *w == needle)
            .count()
    }

    #[test]
    fn the_pages_of_every_part_follow_one_another_in_the_order_of_the_parts() {
        let bytes = bundle(&[
            part("Alpha", 2, None),
            part("Beta", 1, None),
            part("Gamma", 2, None),
        ])
        .expect("bundle");

        let pdf = Pdf::from_bytes(&bytes).expect("opens");
        assert_eq!(pdf.page_count(), 5);
        assert_eq!(
            pdf.text_pages().expect("text"),
            vec![
                lines(&["Alpha 1"]),
                lines(&["Alpha 2"]),
                lines(&["Beta 1"]),
                lines(&["Gamma 1"]),
                lines(&["Gamma 2"]),
            ]
        );
    }

    #[test]
    fn a_label_goes_on_every_page_of_its_part_with_the_page_number_when_there_are_several() {
        let labelled = bundle(&[
            part("Alpha", 3, Some("B1 · KZ 720")),
            part("Beta", 2, Some("B2 · KZ 721")),
            part("Gamma", 1, Some("B3 · KZ 722")),
        ])
        .expect("bundle");
        let plain = bundle(&[
            part("Alpha", 3, None),
            part("Beta", 2, None),
            part("Gamma", 1, None),
        ])
        .expect("bundle");

        assert_eq!(count(&labelled, b"/FreeText"), (3 + 3) + (2 + 2) + 1);
        assert_eq!(count(&labelled, b"/Square"), 0);
        assert_eq!(count(&plain, b"/FreeText"), 0);
        assert_eq!(Pdf::count_of(&labelled), Some(6));
    }

    #[test]
    fn a_part_without_a_label_adds_no_annotation() {
        let bytes = bundle(&[
            part("Cover", 1, None),
            part("Alpha", 2, Some("B1 · KZ 720")),
        ])
        .expect("bundle");

        assert_eq!(count(&bytes, b"/FreeText"), 2 + 2);
        assert_eq!(Pdf::count_of(&bytes), Some(3));
    }

    #[test]
    fn a_single_page_part_gets_a_stamp_without_a_page_number() {
        let bytes = bundle(&[part("Alpha", 1, Some("A1 · Anlage"))]).expect("bundle");

        assert_eq!(count(&bytes, b"/FreeText"), 1);
        assert_eq!(count(&bytes, b"/Square"), 0);
        assert_eq!(Pdf::count_of(&bytes), Some(1));
    }

    #[test]
    fn a_stamp_without_a_note_adds_no_frame_on_any_page() {
        let bytes = bundle(&[part("Alpha", 3, Some("A1 · Anlage"))]).expect("bundle");

        assert_eq!(count(&bytes, b"/FreeText"), 6);
        assert_eq!(count(&bytes, b"/Square"), 0);
        assert_eq!(Pdf::count_of(&bytes), Some(3));
    }

    #[test]
    fn a_label_with_a_note_adds_the_frame_the_heading_and_the_note_on_the_first_page_only() {
        let bytes = bundle(&[noted_part(
            "Alpha",
            2,
            "A1 · Anlage",
            &["Quittung", "Stromrechnung"],
        )])
        .expect("bundle");

        assert_eq!(count(&bytes, b"/Square"), 1);
        assert_eq!(count(&bytes, b"/FreeText"), 6);
        assert_eq!(Pdf::count_of(&bytes), Some(2));
    }

    #[test]
    fn a_short_note_stays_one_line() {
        assert_eq!(wrap_note("Quittung", 5), lines(&["Quittung"]));
    }

    #[test]
    fn a_long_note_is_broken_into_several_lines_that_keep_all_words() {
        let note =
            "Stromrechnung für das Arbeitszimmer im Oktober mit allen Nachweisen zur Nutzung";

        let wrapped = wrap_note(note, 10);

        assert!(wrapped.len() > 1, "{wrapped:?}");
        assert_eq!(wrapped.join(" "), note);
    }

    #[test]
    fn the_line_breaks_of_a_note_are_kept() {
        assert_eq!(
            wrap_note("Quittung\nStromrechnung", 5),
            lines(&["Quittung", "Stromrechnung"])
        );
    }

    #[test]
    fn a_note_longer_than_the_most_lines_ends_the_last_line_with_an_ellipsis() {
        let wrapped = wrap_note("eins\nzwei\ndrei\nvier", 2);

        assert_eq!(wrapped.len(), 2);
        assert_eq!(wrapped[0], "eins");
        assert!(wrapped[1].ends_with('…'), "{wrapped:?}");
    }

    #[test]
    fn a_part_that_is_not_a_pdf_fails_the_whole_bundle() {
        let broken = Part {
            bytes: b"nope".to_vec(),
            label: Some(Label {
                stamp: "B2 · KZ 720".into(),
                note: vec![],
                footer: None,
            }),
        };

        let err = bundle(&[part("Alpha", 1, None), broken]).unwrap_err();

        assert!(matches!(err, AppError::InvalidInput(_)), "{err:?}");
    }

    #[test]
    fn count_of_gives_the_pages_of_a_pdf_and_none_for_anything_else() {
        assert_eq!(Pdf::count_of(&document("Alpha", 3)), Some(3));
        assert_eq!(Pdf::count_of(&document("Alpha", 1)), Some(1));
        assert_eq!(Pdf::count_of(b"nope"), None);
        assert_eq!(Pdf::count_of(b""), None);
    }
}

mod thumbnails {
    use super::super::thumbnail_size;

    #[test]
    fn a_page_is_scaled_to_the_wanted_width_in_its_own_proportions() {
        assert_eq!(thumbnail_size(595.0, 842.0, 600.0), (600.0, 849.0));
    }

    #[test]
    fn a_page_taller_than_four_times_its_width_is_capped_in_height_and_narrowed() {
        assert_eq!(thumbnail_size(1000.0, 8000.0, 600.0), (300.0, 2400.0));
        assert_eq!(thumbnail_size(3.0, 14400.0, 600.0), (1.0, 2400.0));
    }

    #[test]
    fn a_degenerate_page_still_gives_a_pixel() {
        for (width, height) in [(0.0, 0.0), (-5.0, 100.0), (100.0, 0.0)] {
            let (w, h) = thumbnail_size(width, height, 600.0);
            assert!(w >= 1.0 && h >= 1.0, "{width}x{height} gave {w}x{h}");
        }
    }
}

mod pdf {
    use super::*;

    #[test]
    fn a_file_that_is_not_a_pdf_is_invalid_input() {
        let dir = temp_config_dir();
        let path = dir.path().join("notes.txt");
        std::fs::write(&path, "just some text").expect("write");
        assert!(matches!(
            Pdf::open(&path).err(),
            Some(AppError::InvalidInput(_))
        ));
    }

    #[test]
    fn bytes_that_are_not_a_pdf_are_invalid_input() {
        assert!(matches!(
            Pdf::from_bytes(b"nope").err(),
            Some(AppError::InvalidInput(_))
        ));
    }

    #[test]
    fn a_pdf_file_opens_by_path() {
        let dir = temp_config_dir();
        let path = dir.path().join("statement.pdf");
        std::fs::write(&path, demo_month(10, 2026, 10, 141_230).pdf()).expect("write");
        let pdf = Pdf::open(&path).expect("opens");
        assert_eq!(pdf.page_count(), 1);
    }

    #[test]
    fn a_page_renders_as_png() {
        let png = demo_pdf().page_png(0, 300.0).expect("png");
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    }

    #[test]
    fn rendering_past_the_last_page_is_not_found() {
        assert!(matches!(
            demo_pdf().page_png(1, 300.0),
            Err(AppError::NotFound(_))
        ));
    }

    #[test]
    fn a_statement_reads_back_line_for_line_with_its_columns() {
        let statement = demo_month(10, 2026, 10, 141_230);
        let expected: Vec<Vec<String>> = statement
            .text_pages()
            .into_iter()
            .map(|page| {
                page.into_iter()
                    .map(|l| l.trim_end().to_string())
                    .filter(|l| !l.is_empty())
                    .collect()
            })
            .collect();
        let actual: Vec<Vec<String>> = Pdf::from_bytes(&statement.pdf())
            .expect("opens")
            .text_pages()
            .expect("text")
            .into_iter()
            .map(|page| page.into_iter().map(|l| l.trim_end().to_string()).collect())
            .collect();
        assert_eq!(actual, expected);
    }

    #[test]
    fn statement_columns_survive_the_roundtrip() {
        let pages = demo_pdf().text_pages().expect("text");
        let entry = pages[0]
            .iter()
            .find(|l| l.trim_start().starts_with("GEHALT"))
            .expect("salary line");
        assert_eq!(
            &entry[statements::VALUE_COLUMN..statements::VALUE_COLUMN + 10],
            "01.10.2026"
        );
        assert_eq!(entry.chars().count(), statements::WIDTH);
    }
}
