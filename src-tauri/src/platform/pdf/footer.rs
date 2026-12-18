//! A bundled document's page mark, drawn into a redrawn page rather than added as annotations: annotations can't
//! mix colours or keep their spacing (ADR 0110).

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_app_kit::{
    NSColor, NSFont, NSFontAttributeName, NSForegroundColorAttributeName, NSGraphicsContext,
    NSStringDrawing,
};
use objc2_core_foundation::{CFMutableData, CGPoint, CGRect, CGSize};
use objc2_core_graphics::{
    CGContext, CGDataConsumer, CGPDFContextBeginPage, CGPDFContextClose, CGPDFContextCreate,
    CGPDFContextEndPage,
};
use objc2_foundation::{NSDictionary, NSPoint, NSString};
use objc2_pdf_kit::{PDFDisplayBox, PDFPage};

use super::label::ns_font;
use super::write::{Font, MUTED};

pub struct Footer {
    /// Who the bundle is about, each as its label and its value (`Steuernr `, `12 345/6789`).
    pub fields: Vec<(String, String)>,
    /// The bundle's number of the document's first page, and the bundle's page count.
    pub first: usize,
    pub total: usize,
}

/// Points per millimetre.
const MM: f64 = 72.0 / 25.4;
/// From the page's edges to the mark, on every page of an export (ADR 0110).
pub const MARK_MARGIN: f64 = 8.0 * MM;
const MARGIN: f64 = MARK_MARGIN;
const SIZE: f64 = 7.5;
/// The white kept around the mark, so the document's own marks don't crowd it.
const CLEAR: f64 = 2.0 * MM;
const SEPARATOR: &str = " · ";

/// A page's mark as (text, muted) pieces: `Max Muster · Steuernr 12 345/6789 · 3 von 9`, the owner's values and
/// the page's number black, their labels, the separators and `von 9` muted.
pub fn page_mark(fields: &[(&str, &str)], number: usize, total: usize) -> Vec<(String, bool)> {
    let mut pieces: Vec<(String, bool)> = Vec::new();
    for (label, value) in fields {
        if !pieces.is_empty() {
            pieces.push((SEPARATOR.into(), true));
        }
        if !label.is_empty() {
            pieces.push(((*label).into(), true));
        }
        pieces.push(((*value).into(), false));
    }
    if !pieces.is_empty() {
        pieces.push((SEPARATOR.into(), true));
    }
    pieces.push((number.to_string(), false));
    pieces.push((format!(" von {total}"), true));
    pieces
}

/// `page` drawn again as a one-page PDF with the mark of page `index` of its document; None when Core Graphics
/// can't, and the page then goes in without it.
pub(super) fn footed(page: &PDFPage, footer: &Footer, index: usize) -> Option<Vec<u8>> {
    // SAFETY: plain getters on a page.
    let (bounds, rotation) =
        unsafe { (page.boundsForBox(PDFDisplayBox::MediaBox), page.rotation()) };
    let (width, height) = if rotation.rem_euclid(180) == 90 {
        (bounds.size.height, bounds.size.width)
    } else {
        (bounds.size.width, bounds.size.height)
    };
    let media = CGRect::new(CGPoint::new(0.0, 0.0), CGSize::new(width, height));
    let data = CFMutableData::new(None, 0)?;
    let consumer = CGDataConsumer::with_cf_data(Some(&data))?;
    // SAFETY: `media` lives through the call; no extra info.
    let context = unsafe { CGPDFContextCreate(Some(&consumer), &media, None) }?;
    // SAFETY: no page info.
    unsafe { CGPDFContextBeginPage(Some(&context), None) };
    draw_page(&context, page);
    let fields: Vec<(&str, &str)> = footer
        .fields
        .iter()
        .map(|(label, value)| (label.as_str(), value.as_str()))
        .collect();
    draw_mark(
        &context,
        width,
        &page_mark(&fields, footer.first + index, footer.total),
    );
    CGPDFContextEndPage(Some(&context));
    CGPDFContextClose(Some(&context));
    Some(data.to_vec())
}

/// `page` with its annotations, filling a context the size of its rotated media box.
fn draw_page(context: &CGContext, page: &PDFPage) {
    CGContext::save_g_state(Some(context));
    // SAFETY: the context is the size of the page's rotated media box, as these calls expect.
    unsafe {
        page.transformContext_forBox(context, PDFDisplayBox::MediaBox);
        page.drawWithBox_toContext(PDFDisplayBox::MediaBox, context);
    }
    CGContext::restore_g_state(Some(context));
}

/// The pieces right-aligned at the bottom right of a page `width` wide, on white from `CLEAR` above and left of
/// them to the page's right and bottom edges.
fn draw_mark(context: &CGContext, width: f64, pieces: &[(String, bool)]) {
    let font = ns_font(Font::Helvetica, SIZE);
    let (black, grey) = (
        NSColor::blackColor(),
        NSColor::colorWithWhite_alpha(f64::from(MUTED), 1.0),
    );
    let attributed: Vec<(Retained<NSString>, Retained<NSDictionary<_, AnyObject>>)> = pieces
        .iter()
        .map(|(text, muted)| {
            let color = if *muted { &grey } else { &black };
            (NSString::from_str(text), attributes(&font, color))
        })
        .collect();
    // AppKit leaves trailing spaces out of a width, so every prefix is measured with a stop after it.
    let plain = attributes(&font, &black);
    let stop = NSString::from_str("|");
    let measure = |text: &str| {
        let stopped = NSString::from_str(&format!("{text}|"));
        // SAFETY: the dictionary maps the font and colour keys to a font and a colour, as the method expects.
        unsafe {
            stopped.sizeWithAttributes(Some(&plain)).width
                - stop.sizeWithAttributes(Some(&plain)).width
        }
    };
    let whole: String = pieces.iter().map(|(text, _)| text.as_str()).collect();
    let left = width - MARGIN - measure(&whole);
    // SAFETY: as above.
    let height = unsafe { stop.sizeWithAttributes(Some(&plain)).height };
    let x = left - CLEAR;
    CGContext::set_rgb_fill_color(Some(context), 1.0, 1.0, 1.0, 1.0);
    CGContext::fill_rect(
        Some(context),
        CGRect::new(
            CGPoint::new(x, 0.0),
            CGSize::new(width - x, MARGIN + height + CLEAR),
        ),
    );
    let graphics = NSGraphicsContext::graphicsContextWithCGContext_flipped(context, false);
    NSGraphicsContext::saveGraphicsState_class();
    NSGraphicsContext::setCurrentContext(Some(&graphics));
    let mut before = String::new();
    for ((text, attrs), (piece, _)) in attributed.iter().zip(pieces) {
        // SAFETY: as above; the current graphics context draws into `context`.
        unsafe {
            text.drawAtPoint_withAttributes(
                NSPoint::new(left + measure(&before), MARGIN),
                Some(attrs),
            )
        };
        before.push_str(piece);
    }
    NSGraphicsContext::restoreGraphicsState_class();
}

fn attributes(font: &NSFont, color: &NSColor) -> Retained<NSDictionary<NSString, AnyObject>> {
    NSDictionary::from_slices(
        // SAFETY: constant AppKit keys.
        &[unsafe { NSFontAttributeName }, unsafe {
            NSForegroundColorAttributeName
        }],
        &[font.as_ref(), color.as_ref()],
    )
}
