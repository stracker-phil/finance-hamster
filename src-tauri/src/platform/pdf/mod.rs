//! PDFs through PDFKit (ADR 0018, ADR 0037): the text of each page with its layout kept, and pages rendered
//! to PNG. Files are opened read-only and never changed; a page range can be copied into a new PDF.

pub mod layout;
pub mod metrics;
pub mod write;

#[cfg(test)]
mod tests;

use std::ops::Range;
use std::path::Path;

use objc2::AnyThread;
use objc2::rc::Retained;
use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep};
use objc2_foundation::{NSCopying, NSData, NSDictionary, NSRange, NSSize, NSString, NSURL};
use objc2_pdf_kit::{PDFDisplayBox, PDFDocument, PDFPage};

use crate::error::{AppError, AppResult};
use layout::Glyph;

/// A PDF opened by PDFKit.
pub struct Pdf {
    document: Retained<PDFDocument>,
}

// SAFETY: a `PDFDocument` used from one thread at a time is safe; `Pdf` is only moved, never shared.
unsafe impl Send for Pdf {}

impl Pdf {
    pub fn open(path: &Path) -> AppResult<Pdf> {
        let unreadable =
            || AppError::InvalidInput(format!("{} isn't a readable PDF", path.display()));
        let url = file_url(path);
        // SAFETY: `initWithURL` reads the file; it returns None when it isn't a PDF.
        let document = unsafe { PDFDocument::initWithURL(PDFDocument::alloc(), &url) };
        document
            .map(|document| Pdf { document })
            .ok_or_else(unreadable)
    }

    pub fn from_bytes(bytes: &[u8]) -> AppResult<Pdf> {
        let data = NSData::with_bytes(bytes);
        // SAFETY: `initWithData` parses the bytes; it returns None when they aren't a PDF.
        let document = unsafe { PDFDocument::initWithData(PDFDocument::alloc(), &data) };
        document.map(|document| Pdf { document }).ok_or_else(|| {
            AppError::InvalidInput(crate::tr!(
                "The data isn't a readable PDF",
                "Die Daten sind kein lesbares PDF"
            ))
        })
    }

    pub fn page_count(&self) -> usize {
        // SAFETY: a plain getter.
        unsafe { self.document.pageCount() }
    }

    fn page(&self, index: usize) -> AppResult<Retained<PDFPage>> {
        // SAFETY: `pageAtIndex` is only called below `pageCount`.
        (index < self.page_count())
            .then(|| unsafe { self.document.pageAtIndex(index) })
            .flatten()
            .ok_or_else(|| {
                AppError::NotFound(crate::tr!(
                    "The PDF has no page {}",
                    "Das PDF hat keine Seite {}",
                    index + 1
                ))
            })
    }

    /// Each page's lines, laid out as fixed-width text (`layout::lines`).
    pub fn text_pages(&self) -> AppResult<Vec<Vec<String>>> {
        (0..self.page_count()).map(|i| self.text_page(i)).collect()
    }

    pub fn text_page(&self, index: usize) -> AppResult<Vec<String>> {
        let page = self.page(index)?;
        Ok(layout::trim_margin(layout::lines(&glyphs(&page))))
    }

    /// The page count of `bytes` as a PDF; None when they aren't one.
    pub fn count_of(bytes: &[u8]) -> Option<usize> {
        Pdf::from_bytes(bytes).ok().map(|pdf| pdf.page_count())
    }

    /// The pages in `range` as a PDF of their own, each page copied as it is.
    pub fn extract(&self, range: Range<usize>) -> AppResult<Vec<u8>> {
        // SAFETY: a new, empty document.
        let document = unsafe { PDFDocument::new() };
        for (at, index) in range.enumerate() {
            let page = self.page(index)?.copy();
            // SAFETY: `at` is the document's page count, the next free index.
            unsafe { document.insertPage_atIndex(&page, at) };
        }
        // SAFETY: a plain getter; None when PDFKit can't write the document.
        let data = unsafe { document.dataRepresentation() };
        data.map(|d| d.to_vec()).ok_or_else(|| {
            AppError::Internal(crate::tr!(
                "Couldn't copy the PDF pages",
                "Die PDF-Seiten ließen sich nicht kopieren"
            ))
        })
    }

    /// The page as a PNG no wider than `max_width` pixels, keeping its proportions.
    pub fn page_png(&self, index: usize, max_width: f64) -> AppResult<Vec<u8>> {
        let page = self.page(index)?;
        // SAFETY: plain getters and PDFKit's own thumbnail renderer.
        let image = unsafe {
            let bounds = page.boundsForBox(PDFDisplayBox::CropBox);
            let (width, height) =
                thumbnail_size(bounds.size.width, bounds.size.height, max_width);
            let size = NSSize::new(width, height);
            page.thumbnailOfSize_forBox(size, PDFDisplayBox::CropBox)
        };
        let failed = || {
            AppError::Internal(crate::tr!(
                "Couldn't render the PDF page",
                "Die PDF-Seite ließ sich nicht darstellen"
            ))
        };
        let tiff = image.TIFFRepresentation().ok_or_else(failed)?;
        let bitmap = NSBitmapImageRep::imageRepWithData(&tiff).ok_or_else(failed)?;
        // SAFETY: an empty property dictionary is valid for every file type.
        let png = unsafe {
            bitmap.representationUsingType_properties(
                NSBitmapImageFileType::PNG,
                &NSDictionary::new(),
            )
        };
        Ok(png.ok_or_else(failed)?.to_vec())
    }
}

/// The tallest thumbnail, as a multiple of its width: a page with an extreme crop box must not ask for a
/// bitmap of gigabytes.
const MAX_ASPECT: f64 = 4.0;

/// The thumbnail's pixel size for a page of `page_width` × `page_height` points: `max_width` wide in the
/// page's proportions, and for a page taller than `MAX_ASPECT` times its width, that tall and narrower.
fn thumbnail_size(page_width: f64, page_height: f64, max_width: f64) -> (f64, f64) {
    let page_width = page_width.max(1.0);
    let page_height = page_height.max(1.0);
    let max_height = max_width * MAX_ASPECT;
    let scale = (max_width / page_width).min(max_height / page_height);
    (
        (page_width * scale).round().max(1.0),
        (page_height * scale).round().max(1.0),
    )
}

/// Every visible character of the page with its box. The characters come from the page's text, where PDFKit
/// marks line breaks; each box comes from a one-character selection, which matches that text index (the
/// `characterBoundsAtIndex` index does not count PDFKit's line breaks).
fn glyphs(page: &PDFPage) -> Vec<Glyph> {
    // SAFETY: read-only queries with indexes below the page text's length.
    unsafe {
        let Some(text) = page.string() else {
            return Vec::new();
        };
        let units: Vec<u16> = text.to_string().encode_utf16().collect();
        let mut out = Vec::new();
        let mut index = 0usize;
        for c in char::decode_utf16(units.iter().copied()) {
            let c = c.unwrap_or(char::REPLACEMENT_CHARACTER);
            let at = index;
            index += c.len_utf16();
            if c.is_whitespace() {
                continue;
            }
            let Some(selection) = page.selectionForRange(NSRange::new(at, c.len_utf16())) else {
                continue;
            };
            let r = selection.boundsForPage(page);
            if r.size.width > 0.0 {
                out.push(Glyph {
                    c,
                    x: r.origin.x,
                    y: r.origin.y,
                    width: r.size.width,
                    height: r.size.height,
                });
            }
        }
        out
    }
}

/// One PDF of a bundle, with the label its first page gets in the top margin; one line per `\n`.
pub struct Part {
    pub bytes: Vec<u8>,
    pub label: Option<String>,
}

/// The parts' pages one after the other, each part's first page labelled; a part that isn't a readable PDF
/// fails the whole bundle, so callers put a placeholder page in its place.
pub fn bundle(parts: &[Part]) -> AppResult<Vec<u8>> {
    // SAFETY: a new, empty document.
    let document = unsafe { PDFDocument::new() };
    let mut at = 0;
    for part in parts {
        let pdf = Pdf::from_bytes(&part.bytes)?;
        for index in 0..pdf.page_count() {
            let page = pdf.page(index)?.copy();
            if index == 0
                && let Some(label) = &part.label
            {
                label_page(&page, label);
            }
            // SAFETY: `at` is the document's page count, the next free index.
            unsafe { document.insertPage_atIndex(&page, at) };
            at += 1;
        }
    }
    // SAFETY: a plain getter; None when PDFKit can't write the document.
    let data = unsafe { document.dataRepresentation() };
    data.map(|d| d.to_vec()).ok_or_else(|| {
        AppError::Internal(crate::tr!(
            "Couldn't put the PDFs together",
            "Die PDFs ließen sich nicht zusammenfügen"
        ))
    })
}

/// A small text box at the page's top right, inside its crop.
fn label_page(page: &PDFPage, label: &str) {
    use objc2_app_kit::{NSColor, NSFont};
    use objc2_foundation::{NSPoint, NSRect};
    use objc2_pdf_kit::{PDFAnnotation, PDFAnnotationSubtypeFreeText};
    const LINE: f64 = 11.5;
    let lines = label.lines().count().max(1);
    let height = 16.0 + (lines - 1) as f64 * LINE;
    // As wide as the longest line with some room, so the label ends at the page's right edge.
    let widest = label
        .lines()
        .map(|line| metrics::width(write::Font::HelveticaBold, 9.0, line))
        .fold(0.0, f32::max);
    let width = f64::from(widest) + 16.0;
    // SAFETY: plain getters and setters on a page and an annotation made here.
    unsafe {
        let crop = page.boundsForBox(PDFDisplayBox::CropBox);
        let bounds = NSRect::new(
            NSPoint::new(
                crop.origin.x + crop.size.width - width - 12.0,
                crop.origin.y + crop.size.height - height - 8.0,
            ),
            NSSize::new(width, height),
        );
        let note = PDFAnnotation::initWithBounds_forType_withProperties(
            PDFAnnotation::alloc(),
            bounds,
            PDFAnnotationSubtypeFreeText,
            None,
        );
        note.setContents(Some(&NSString::from_str(label)));
        // The font the widths above are measured in, so PDFKit wraps no line of its own.
        let font = NSFont::fontWithName_size(&NSString::from_str("Helvetica-Bold"), 9.0)
            .unwrap_or_else(|| NSFont::boldSystemFontOfSize(9.0));
        note.setFont(Some(&font));
        note.setColor(&NSColor::colorWithWhite_alpha(1.0, 0.9));
        page.addAnnotation(&note);
    }
}

/// A `file://` URL for a local path.
pub fn file_url(path: &Path) -> Retained<NSURL> {
    NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()))
}
