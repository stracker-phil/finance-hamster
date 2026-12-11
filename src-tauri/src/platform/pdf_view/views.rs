//! The AppKit classes behind the preview: a delegate that swallows link clicks and a PDFView that hands clicks
//! and the page's keys to the webview.

use std::cell::RefCell;

use objc2::rc::Retained;
use objc2::runtime::{NSObject, NSObjectProtocol};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{NSEvent, NSEventModifierFlags, NSResponder, NSView};
use objc2_foundation::{NSPoint, NSRect, NSURL};
use objc2_pdf_kit::{PDFView, PDFViewDelegate};

use super::superview;

define_class!(
    /// Answers PDFView's link clicks by doing nothing, so the preview never navigates or opens a URL.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    pub(super) struct LinkBlocker;

    unsafe impl NSObjectProtocol for LinkBlocker {}

    unsafe impl PDFViewDelegate for LinkBlocker {
        #[unsafe(method(PDFViewWillClickOnLink:withURL:))]
        fn will_click_on_link(&self, _sender: &PDFView, _url: &NSURL) {}
    }
);

impl LinkBlocker {
    pub(super) fn new(mtm: MainThreadMarker) -> Retained<Self> {
        // SAFETY: `init` on a fresh NSObject subclass without ivars.
        unsafe { msg_send![Self::alloc(mtm), init] }
    }
}

/// Where clicks pass through the view to the page, in the coordinates of the view's superview.
#[derive(Default)]
pub(super) struct PassThrough {
    pub(super) holes: Vec<NSRect>,
    pub(super) click_through: bool,
}

fn contains(rect: NSRect, point: NSPoint) -> bool {
    point.x >= rect.origin.x
        && point.x < rect.origin.x + rect.size.width
        && point.y >= rect.origin.y
        && point.y < rect.origin.y + rect.size.height
}

define_class!(
    /// A PDFView that hands clicks to the page where an overlay sits above it.
    #[unsafe(super(PDFView, NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = RefCell<PassThrough>]
    pub(super) struct PreviewView;

    unsafe impl NSObjectProtocol for PreviewView {}

    impl PreviewView {
        /// `point` is in the superview's coordinates; None lets the view below, the webview, take it.
        #[unsafe(method_id(hitTest:))]
        fn hit_test(&self, point: NSPoint) -> Option<Retained<NSView>> {
            let passes = {
                let through = self.ivars().borrow();
                through.click_through || through.holes.iter().any(|&hole| contains(hole, point))
            };
            if passes {
                None
            } else {
                // SAFETY: NSView's own hit test with the same argument.
                unsafe { msg_send![super(self), hitTest: point] }
            }
        }

        /// Esc and the page's letter keys (`useStepKeys`, `useWindowKeys`) belong to the page, so they go to the
        /// webview below with the focus; arrows stay with the PDF.
        #[unsafe(method(keyDown:))]
        fn key_down(&self, event: &NSEvent) {
            if is_page_key(event)
                && let Some(webview) = view_below(self)
            {
                if let Some(window) = self.window() {
                    window.makeFirstResponder(Some(&webview));
                }
                // SAFETY: the webview's keyDown: (an NSResponder) with the event AppKit handed this view.
                unsafe { msg_send![&*webview, keyDown: event] }
            } else {
                // SAFETY: PDFView's own keyDown: with the same event.
                unsafe { msg_send![super(self), keyDown: event] }
            }
        }
    }
);

/// Carbon's `kVK_Escape`.
const ESCAPE_KEY_CODE: u16 = 53;

/// Single letters the page binds, typed without a modifier.
const PAGE_LETTERS: [&str; 6] = ["h", "j", "k", "l", "n", "p"];

fn is_page_key(event: &NSEvent) -> bool {
    if event.keyCode() == ESCAPE_KEY_CODE {
        return true;
    }
    let modifiers = NSEventModifierFlags::Shift
        | NSEventModifierFlags::Control
        | NSEventModifierFlags::Option
        | NSEventModifierFlags::Command;
    if event.modifierFlags().intersects(modifiers) {
        return false;
    }
    event
        .charactersIgnoringModifiers()
        .is_some_and(|typed| PAGE_LETTERS.contains(&typed.to_string().as_str()))
}

/// The sibling the view is placed right above: the webview.
fn view_below(view: &NSView) -> Option<Retained<NSView>> {
    let siblings = superview(view)?.subviews();
    let at = siblings.iter().position(|v| std::ptr::eq(&*v, view))?;
    at.checked_sub(1).map(|below| siblings.objectAtIndex(below))
}

impl PreviewView {
    pub(super) fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(RefCell::new(PassThrough::default()));
        // SAFETY: PDFView's designated initializer on a fresh instance.
        unsafe { msg_send![super(this), initWithFrame: NSRect::ZERO] }
    }
}
