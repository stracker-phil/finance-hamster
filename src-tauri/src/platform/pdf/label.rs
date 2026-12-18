//! The label on a bundled document's pages: its stamp at the top right, always in the same place, on a document
//! of several pages its page number, and on the first page the owner's note in a framed box headed "NOTIZ", so it
//! reads as added, not as part of the document.

use objc2::AnyThread;
use objc2::rc::Retained;
use objc2_app_kit::{NSColor, NSFont};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
use objc2_pdf_kit::{
    PDFAnnotation, PDFAnnotationSubtypeFreeText, PDFAnnotationSubtypeSquare, PDFBorder,
    PDFDisplayBox, PDFPage,
};

use super::footer::Footer;
use super::metrics;
use super::write::Font;

/// What a document's first page is labelled with.
pub struct Label {
    /// `B3 · KZ 720`
    pub stamp: String,
    /// The note's lines as [`wrap_note`] breaks them; empty for no note box.
    pub note: Vec<String>,
    /// Drawn into each page by `footer::footed`, after the label.
    pub footer: Option<Footer>,
}

/// Points per millimetre.
const MM: f64 = 72.0 / 25.4;
const MARGIN: f64 = 8.0 * MM;
const STAMP_SIZE: f64 = 11.0;
const PAGE_OF_SIZE: f64 = 7.0;
const BOX_WIDTH: f64 = 70.0 * MM;
const BOX_GAP: f64 = 2.0 * MM;
const PADDING: f64 = 2.5 * MM;
const HEADING: &str = "NOTIZ";
const HEADING_SIZE: f64 = 5.0;
const NOTE_SIZE: f64 = 8.5;
const NOTE_LINE: f64 = 11.0;
/// A one-line text's height per point of font size.
const LINE_HEIGHT: f64 = 1.25;
/// The room PDFKit keeps beside (X) and above (Y) a free text's contents; its box is this much larger than the
/// text.
const INSET_X: f64 = 12.0;
const INSET_Y: f64 = 3.0;
/// Of [`INSET_X`], what PDFKit keeps left of a free text's contents; the rest stays free on its right.
const INSET_LEFT: f64 = 1.4;
/// Shades of grey for the note box's frame and heading, as printed.
const FRAME_GREY: f64 = 0.55;
const HEADING_GREY: f64 = 0.45;

/// `note` broken into the lines that fit the note box, at most `most`.
pub fn wrap_note(note: &str, most: usize) -> Vec<String> {
    let width = BOX_WIDTH - 2.0 * PADDING - INSET_X;
    metrics::wrap(Font::Helvetica, NOTE_SIZE as f32, note, width as f32, most)
}

/// Labels page `index` of a `count`-page document.
pub(super) fn label_page(page: &PDFPage, label: &Label, index: usize, count: usize) {
    // SAFETY: a plain getter on a page.
    let crop = unsafe { page.boundsForBox(PDFDisplayBox::CropBox) };
    let right = crop.origin.x + crop.size.width - MARGIN;
    let top = crop.origin.y + crop.size.height - MARGIN;
    let black = NSColor::blackColor();
    let mut bottom = add_tag(
        page,
        &label.stamp,
        Font::HelveticaBold,
        STAMP_SIZE,
        &black,
        right,
        top,
    );
    if count > 1 {
        let grey = NSColor::colorWithWhite_alpha(HEADING_GREY, 1.0);
        let page_of = format!("{} von {count}", index + 1);
        bottom = add_tag(
            page,
            &page_of,
            Font::Helvetica,
            PAGE_OF_SIZE,
            &grey,
            right,
            bottom,
        );
    }
    if index == 0 && !label.note.is_empty() {
        add_note_box(page, &label.note, right, bottom - BOX_GAP);
    }
}

pub(super) fn ns_font(font: Font, size: f64) -> Retained<NSFont> {
    NSFont::fontWithName_size(&NSString::from_str(font.base_name()), size)
        .unwrap_or_else(|| NSFont::systemFontOfSize(size))
}

fn tag_height(size: f64) -> f64 {
    size * LINE_HEIGHT + INSET_Y
}

/// One line on white, its text's right edge at `right` and its top at `top`; returns where its box ends below.
fn add_tag(
    page: &PDFPage,
    contents: &str,
    font: Font,
    size: f64,
    color: &NSColor,
    right: f64,
    top: f64,
) -> f64 {
    let text_width = f64::from(metrics::width(font, size as f32, contents));
    let width = text_width + INSET_X;
    let height = tag_height(size);
    // The text, not its box, ends at `right`, in line with the note box and the page mark.
    let left = right - text_width - INSET_LEFT;
    let bounds = rect(left, top - height, width, height);
    add(
        page,
        &text(bounds, contents, font, size, color, &NSColor::whiteColor()),
    );
    top - height
}

fn add_note_box(page: &PDFPage, note: &[String], right: f64, top: f64) {
    let heading_height = HEADING_SIZE * LINE_HEIGHT + INSET_Y;
    let note_lines = note.len() as f64 * NOTE_LINE;
    let box_height = 2.0 * PADDING + heading_height + note_lines;
    add(
        page,
        &frame(rect(
            right - BOX_WIDTH,
            top - box_height,
            BOX_WIDTH,
            box_height,
        )),
    );

    let left = right - BOX_WIDTH + PADDING;
    let width = BOX_WIDTH - 2.0 * PADDING;
    let heading_top = top - PADDING;
    let heading = rect(left, heading_top - heading_height, width, heading_height);
    let grey = NSColor::colorWithWhite_alpha(HEADING_GREY, 1.0);
    add(
        page,
        &text(
            heading,
            HEADING,
            Font::HelveticaBold,
            HEADING_SIZE,
            &grey,
            &NSColor::clearColor(),
        ),
    );
    let note_height = note_lines + INSET_Y;
    let body = rect(
        left,
        heading_top - heading_height - note_height,
        width,
        note_height,
    );
    add(
        page,
        &text(
            body,
            &note.join("\n"),
            Font::Helvetica,
            NOTE_SIZE,
            &NSColor::blackColor(),
            &NSColor::clearColor(),
        ),
    );
}

fn rect(x: f64, y: f64, width: f64, height: f64) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(width, height))
}

/// A white box with a thin grey frame.
fn frame(bounds: NSRect) -> Retained<PDFAnnotation> {
    // SAFETY: a new annotation and plain setters on it.
    unsafe {
        let square = PDFAnnotation::initWithBounds_forType_withProperties(
            PDFAnnotation::alloc(),
            bounds,
            PDFAnnotationSubtypeSquare,
            None,
        );
        let border = PDFBorder::new();
        border.setLineWidth(0.5);
        square.setBorder(Some(&border));
        square.setColor(&NSColor::colorWithWhite_alpha(FRAME_GREY, 1.0));
        square.setInteriorColor(Some(&NSColor::whiteColor()));
        square
    }
}

/// A free text whose lines are already broken; its box leaves PDFKit no reason to wrap them again.
fn text(
    bounds: NSRect,
    contents: &str,
    font: Font,
    size: f64,
    color: &NSColor,
    fill: &NSColor,
) -> Retained<PDFAnnotation> {
    // SAFETY: a new annotation and plain setters on it.
    unsafe {
        let annotation = PDFAnnotation::initWithBounds_forType_withProperties(
            PDFAnnotation::alloc(),
            bounds,
            PDFAnnotationSubtypeFreeText,
            None,
        );
        annotation.setContents(Some(&NSString::from_str(contents)));
        annotation.setFont(Some(&ns_font(font, size)));
        annotation.setFontColor(Some(color));
        annotation.setColor(fill);
        annotation
    }
}

fn add(page: &PDFPage, annotation: &PDFAnnotation) {
    // SAFETY: the page takes its own reference to the annotation.
    unsafe { page.addAnnotation(annotation) };
}
