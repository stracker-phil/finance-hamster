//! A small PDF writer: A4 pages of positioned text in the standard fonts, WinAnsi-encoded, with lines and
//! shaded boxes for tables. Enough for synthetic statements and the year report; no images, no compression.

use std::fmt::Write as _;

pub const A4_WIDTH: f32 = 595.0;
pub const A4_HEIGHT: f32 = 842.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Font {
    Courier,
    CourierBold,
    Helvetica,
    HelveticaBold,
    HelveticaOblique,
    HelveticaBoldOblique,
}

impl Font {
    const ALL: [Font; 6] = [
        Font::Courier,
        Font::CourierBold,
        Font::Helvetica,
        Font::HelveticaBold,
        Font::HelveticaOblique,
        Font::HelveticaBoldOblique,
    ];

    pub(super) fn base_name(self) -> &'static str {
        match self {
            Font::Courier => "Courier",
            Font::CourierBold => "Courier-Bold",
            Font::Helvetica => "Helvetica",
            Font::HelveticaBold => "Helvetica-Bold",
            Font::HelveticaOblique => "Helvetica-Oblique",
            Font::HelveticaBoldOblique => "Helvetica-BoldOblique",
        }
    }

    fn resource(self) -> &'static str {
        match self {
            Font::Courier => "F1",
            Font::CourierBold => "F2",
            Font::Helvetica => "F3",
            Font::HelveticaBold => "F4",
            Font::HelveticaOblique => "F5",
            Font::HelveticaBoldOblique => "F6",
        }
    }
}

/// One piece of text; `x` and `y` are points from the page's bottom left, `y` the baseline.
#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    pub x: f32,
    pub y: f32,
    pub size: f32,
    pub font: Font,
    pub text: String,
}

pub type Page = Vec<Run>;

/// A straight line, `width` points thick, in a gray from 0 (black) to 1 (white).
#[derive(Clone, Debug, PartialEq)]
pub struct Stroke {
    pub from: (f32, f32),
    pub to: (f32, f32),
    pub width: f32,
    pub gray: f32,
}

/// A filled box from its bottom left corner, in a gray from 0 (black) to 1 (white).
#[derive(Clone, Debug, PartialEq)]
pub struct Fill {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub gray: f32,
}

/// A page with shapes under its text.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sheet {
    pub fills: Vec<Fill>,
    pub strokes: Vec<Stroke>,
    pub runs: Vec<Run>,
    /// Text in [`MUTED`] gray, such as the labels beside the values they name.
    pub muted: Vec<Run>,
}

pub(super) const MUTED: f32 = 0.5;

/// A character in WinAnsiEncoding; anything it lacks becomes `?`.
fn win_ansi(c: char) -> u8 {
    match c {
        ' '..='~' => c as u8,
        '\u{a0}'..='\u{ff}' => c as u32 as u8,
        '€' => 0x80,
        '‚' => 0x82,
        '„' => 0x84,
        '…' => 0x85,
        '‘' => 0x91,
        '’' => 0x92,
        '“' => 0x93,
        '”' => 0x94,
        '•' => 0x95,
        '–' => 0x96,
        '—' => 0x97,
        '−' => b'-',
        _ => b'?',
    }
}

/// A PDF string literal: `(` and `)` and `\` escaped, bytes outside ASCII written in octal.
fn literal(text: &str) -> String {
    let mut out = String::from("(");
    for byte in text.chars().map(win_ansi) {
        match byte {
            b'(' | b')' | b'\\' => {
                out.push('\\');
                out.push(byte as char);
            }
            0x20..=0x7e => out.push(byte as char),
            _ => {
                let _ = write!(out, "\\{byte:03o}");
            }
        }
    }
    out.push(')');
    out
}

fn content(sheet: &Sheet) -> String {
    let mut out = String::new();
    for f in &sheet.fills {
        let _ = writeln!(
            out,
            "{:.2} g {:.2} {:.2} {:.2} {:.2} re f",
            f.gray, f.x, f.y, f.width, f.height
        );
    }
    for s in &sheet.strokes {
        let _ = writeln!(
            out,
            "{:.2} G {:.2} w {:.2} {:.2} m {:.2} {:.2} l S",
            s.gray, s.width, s.from.0, s.from.1, s.to.0, s.to.1
        );
    }
    if !sheet.fills.is_empty() {
        out.push_str("0 g\n");
    }
    for run in &sheet.runs {
        text_run(&mut out, run);
    }
    if !sheet.muted.is_empty() {
        let _ = writeln!(out, "{MUTED:.2} g");
        for run in &sheet.muted {
            text_run(&mut out, run);
        }
        out.push_str("0 g\n");
    }
    out
}

fn text_run(out: &mut String, run: &Run) {
    let _ = writeln!(
        out,
        "BT /{} {:.2} Tf {:.2} {:.2} Td {} Tj ET",
        run.font.resource(),
        run.size,
        run.x,
        run.y,
        literal(&run.text)
    );
}

const FIRST_FONT_OBJECT: usize = 3;

/// The document's bytes. Object numbers: 1 catalog, 2 page tree, then the fonts, then a page and its content
/// stream per page.
pub fn write(pages: &[Page]) -> Vec<u8> {
    let sheets: Vec<Sheet> = pages
        .iter()
        .map(|runs| Sheet {
            runs: runs.clone(),
            ..Sheet::default()
        })
        .collect();
    write_sheets(&sheets)
}

/// The document's bytes for pages with shapes.
pub fn write_sheets(pages: &[Sheet]) -> Vec<u8> {
    serialize(&objects(pages))
}

fn objects(pages: &[Sheet]) -> Vec<String> {
    let first_page = FIRST_FONT_OBJECT + Font::ALL.len();
    let mut objects: Vec<String> = Vec::new();
    objects.push("<< /Type /Catalog /Pages 2 0 R >>".into());
    let kids: Vec<String> = (0..pages.len())
        .map(|i| format!("{} 0 R", first_page + 2 * i))
        .collect();
    objects.push(format!(
        "<< /Type /Pages /Kids [{}] /Count {} >>",
        kids.join(" "),
        pages.len()
    ));
    for font in Font::ALL {
        objects.push(format!(
            "<< /Type /Font /Subtype /Type1 /BaseFont /{} /Encoding /WinAnsiEncoding >>",
            font.base_name()
        ));
    }
    let fonts: Vec<String> = Font::ALL
        .iter()
        .enumerate()
        .map(|(i, f)| format!("/{} {} 0 R", f.resource(), FIRST_FONT_OBJECT + i))
        .collect();
    for (i, page) in pages.iter().enumerate() {
        let stream = content(page);
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {A4_WIDTH} {A4_HEIGHT}] /Resources << /Font << {} >> >> /Contents {} 0 R >>",
            fonts.join(" "),
            first_page + 2 * i + 1
        ));
        objects.push(format!(
            "<< /Length {} >>\nstream\n{stream}endstream",
            stream.len()
        ));
    }
    objects
}

fn serialize(objects: &[String]) -> Vec<u8> {
    let size = objects.len() + 1;
    let mut out = String::from("%PDF-1.4\n");
    let mut offsets = Vec::with_capacity(objects.len());
    for (i, object) in objects.iter().enumerate() {
        offsets.push(out.len());
        let _ = write!(out, "{} 0 obj\n{object}\nendobj\n", i + 1);
    }
    let xref = out.len();
    let _ = write!(out, "xref\n0 {size}\n0000000000 65535 f \n");
    for offset in offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n"
    );
    out.into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::pdf::Pdf;

    fn run(y: f32, font: Font, text: &str) -> Run {
        Run {
            x: 50.0,
            y,
            size: 10.0,
            font,
            text: text.into(),
        }
    }

    fn text_of(bytes: &[u8]) -> Vec<String> {
        Pdf::from_bytes(bytes)
            .unwrap()
            .text_pages()
            .unwrap()
            .into_iter()
            .map(|lines| lines.join("\n"))
            .collect()
    }

    #[test]
    fn a_sheet_with_a_fill_a_stroke_and_text_is_a_pdf_with_readable_text() {
        let sheet = Sheet {
            fills: vec![Fill {
                x: 46.0,
                y: 700.0,
                width: 500.0,
                height: 20.0,
                gray: 0.9,
            }],
            strokes: vec![Stroke {
                from: (50.0, 690.0),
                to: (545.0, 690.0),
                width: 0.5,
                gray: 0.5,
            }],
            runs: vec![run(705.0, Font::HelveticaBold, "Beispiel Übersicht")],
            muted: Vec::new(),
        };

        let bytes = write_sheets(&[sheet]);

        assert!(bytes.starts_with(b"%PDF-1.4"));
        let pdf = Pdf::from_bytes(&bytes).unwrap();
        assert_eq!(pdf.page_count(), 1);
        assert!(text_of(&bytes)[0].contains("Beispiel Übersicht"));
    }

    #[test]
    fn plain_runs_are_written_one_page_each() {
        let bytes = write(&[
            vec![run(780.0, Font::Courier, "Erste Seite")],
            vec![run(780.0, Font::Helvetica, "Zweite Seite")],
        ]);

        assert_eq!(Pdf::from_bytes(&bytes).unwrap().page_count(), 2);
        let pages = text_of(&bytes);
        assert!(pages[0].contains("Erste Seite"), "{pages:?}");
        assert!(pages[1].contains("Zweite Seite"), "{pages:?}");
    }

    #[test]
    fn plain_runs_and_a_sheet_of_the_same_runs_give_the_same_bytes() {
        let runs = vec![run(780.0, Font::Courier, "Gleich")];

        assert_eq!(
            write(&[runs.clone()]),
            write_sheets(&[Sheet {
                runs,
                ..Sheet::default()
            }])
        );
    }

    fn stream_of(bytes: &[u8]) -> String {
        String::from_utf8(bytes.to_vec()).unwrap()
    }

    #[test]
    fn muted_runs_are_written_in_gray_after_the_black_runs_and_the_gray_is_reset() {
        let sheet = Sheet {
            runs: vec![run(705.0, Font::Helvetica, "Schwarz")],
            muted: vec![run(690.0, Font::Helvetica, "Grau")],
            ..Sheet::default()
        };

        let text = stream_of(&write_sheets(&[sheet]));

        let black = text.find("(Schwarz) Tj ET").unwrap();
        let gray = text.find("0.50 g\n").unwrap();
        let muted = text.find("(Grau) Tj ET").unwrap();
        let reset = text.rfind("0 g\n").unwrap();
        assert!(black < gray && gray < muted && muted < reset, "{text}");
    }

    #[test]
    fn a_sheet_without_muted_runs_sets_no_gray_for_its_text() {
        let sheet = Sheet {
            runs: vec![run(705.0, Font::Helvetica, "Schwarz")],
            ..Sheet::default()
        };

        let text = stream_of(&write_sheets(&[sheet]));

        assert!(!text.contains("0.50 g"), "{text}");
    }

    #[test]
    fn muted_text_is_readable_in_the_pdf() {
        let sheet = Sheet {
            muted: vec![run(690.0, Font::Helvetica, "Steuernr Grau")],
            ..Sheet::default()
        };

        let pages = text_of(&write_sheets(&[sheet]));

        assert!(pages[0].contains("Steuernr Grau"), "{pages:?}");
    }

    #[test]
    fn brackets_and_backslashes_in_text_do_not_break_the_page() {
        let bytes = write(&[vec![run(780.0, Font::Helvetica, "Summe (brutto) a\\b")]]);

        let pages = text_of(&bytes);
        assert_eq!(pages.len(), 1);
        for word in ["Summe", "brutto"] {
            assert!(pages[0].contains(word), "{word}: {:?}", pages[0]);
        }
    }
}
