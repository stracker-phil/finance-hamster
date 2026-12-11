//! Placing the view: the page's boxes in AppKit coordinates, the overlays cut out of it and a pinch zoom kept.

use objc2_app_kit::NSView;
use objc2_core_graphics::CGMutablePath;
use objc2_foundation::{NSPoint, NSRect, NSSize};
use objc2_pdf_kit::PDFView;
use objc2_quartz_core::{CAShapeLayer, kCAFillRuleEvenOdd};

use super::{Frame, superview};

/// A pinch zooms without turning auto scale off, so the next frame change, even to the same size, would snap the
/// page back to fit; once zoomed, the view keeps its scale until the next document. A fresh document and a view
/// without a frame have no fit to compare with yet, so their scale only looks zoomed.
pub(super) fn keep_zoom(view: &PDFView) {
    let size = view.frame().size;
    if size.width < 1.0 || size.height < 1.0 {
        return;
    }
    // SAFETY: getters and a setter, called on the main thread.
    unsafe {
        if view.autoScales() && (view.scaleFactor() - view.scaleFactorForSizeToFit()).abs() > 0.001
        {
            view.setAutoScales(false);
        }
    }
}

/// Masks the view so it draws nothing inside `holes`: rounded boxes in superview coordinates; no holes, no mask.
pub(super) fn cut_out(view: &NSView, holes: &[(NSRect, f64)]) {
    let Some(layer) = view.layer() else {
        return;
    };
    let Some(parent) = superview(view) else {
        return;
    };
    if holes.is_empty() {
        // SAFETY: removing the mask on the main thread.
        unsafe { layer.setMask(None) };
        return;
    }
    let path = CGMutablePath::new();
    // SAFETY: shapes added to a fresh path without a transform; each radius fits its box.
    unsafe {
        CGMutablePath::add_rect(Some(&path), std::ptr::null(), view.bounds());
        for &(hole, radius) in holes {
            let local = view.convertRect_fromView(hole, Some(&parent));
            let radius = radius
                .min(local.size.width / 2.0)
                .min(local.size.height / 2.0);
            CGMutablePath::add_rounded_rect(Some(&path), std::ptr::null(), local, radius, radius);
        }
    }
    let mask = CAShapeLayer::new();
    mask.setFrame(view.bounds());
    mask.setPath(Some(&path));
    // SAFETY: a static string constant of QuartzCore.
    mask.setFillRule(unsafe { kCAFillRuleEvenOdd });
    // SAFETY: a fresh layer as the view's mask, on the main thread.
    unsafe { layer.setMask(Some(&mask)) };
}
/// A box of the page in the coordinates of the webview's superview, which may count from the bottom.
pub(super) fn native_frame(webview: &NSView, frame: Frame) -> NSRect {
    let outer = webview.frame();
    let flipped = superview(webview).is_some_and(|parent| parent.isFlipped());
    let y = if flipped {
        outer.origin.y + frame.y
    } else {
        outer.origin.y + outer.size.height - frame.y - frame.height
    };
    NSRect::new(
        NSPoint::new(outer.origin.x + frame.x, y),
        NSSize::new(frame.width, frame.height),
    )
}
