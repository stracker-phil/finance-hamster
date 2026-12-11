//! The native PDF preview (ADR 0037): a PDFKit `PDFView` placed above the main window's webview, over the
//! page's placeholder. Text can be selected and copied; links are swallowed and PDFKit runs no PDF
//! JavaScript. Overlays the page draws above it cut holes into it (ADR 0057). Every change runs on the main
//! thread inside `with_webview`.

mod frame;
mod views;

use std::cell::RefCell;
use std::path::PathBuf;

use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{AnyThread, DefinedClass, MainThreadMarker};
use objc2_app_kit::{NSView, NSWindowOrderingMode};
use objc2_foundation::NSRect;
use objc2_pdf_kit::{PDFDisplayMode, PDFDocument, PDFView};
use serde::Deserialize;
use tauri::WebviewWindow;
use ts_rs::TS;

use self::frame::{cut_out, keep_zoom, native_frame};
use self::views::{LinkBlocker, PassThrough, PreviewView};
use crate::error::{AppError, AppResult};
use crate::platform::pdf::file_url;

/// The placeholder's box in CSS pixels, relative to the webview's top left.
#[derive(Deserialize, Clone, Copy, Debug, Default, PartialEq, TS)]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct Frame {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// An overlay's box with its corner radius, in the same coordinates as `Frame`.
#[derive(Deserialize, Clone, Copy, Debug, Default, PartialEq, TS)]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct Hole {
    pub frame: Frame,
    pub radius: f64,
}

/// What the page draws above the preview right now.
#[derive(Deserialize, Clone, Debug, Default, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct Covers {
    /// A sheet is open: the view hides.
    pub hidden: bool,
    /// Overlays the view leaves out and lets clicks through.
    pub holes: Vec<Hole>,
    /// Every click on the view goes to the page, so a click beside an open menu closes it.
    pub click_through: bool,
}

pub enum Change {
    Show { path: PathBuf, frame: Frame },
    Move(Frame),
    Hide,
    Cover(Covers),
}
/// The view and its delegate, which PDFView holds only weakly.
struct NativeView {
    view: Retained<PreviewView>,
    _link_blocker: Retained<LinkBlocker>,
}

#[derive(Default)]
struct Preview {
    native: Option<NativeView>,
    frame: Frame,
    shown: bool,
    /// A document just set: PDFKit fits it to the first real frame before the zoom is compared.
    fresh: bool,
    covers: Covers,
}

fn create_view(webview: &NSView, mtm: MainThreadMarker) -> NativeView {
    let blocker = LinkBlocker::new(mtm);
    let view = PreviewView::new(mtm);
    // SAFETY: configuring a fresh view on the main thread.
    unsafe {
        view.setAutoScales(true);
        view.setDisplayMode(PDFDisplayMode::SinglePageContinuous);
        view.setDelegate(Some(ProtocolObject::from_ref(&*blocker)));
    }
    view.setWantsLayer(true);
    view.setHidden(true);
    if let Some(parent) = superview(webview) {
        parent.addSubview_positioned_relativeTo(&view, NSWindowOrderingMode::Above, Some(webview));
    }
    NativeView {
        view,
        _link_blocker: blocker,
    }
}

thread_local! {
    static PREVIEW: RefCell<Preview> = RefCell::new(Preview::default());
}

impl Preview {
    fn ensure_view(&mut self, webview: &NSView, mtm: MainThreadMarker) -> &PDFView {
        &self
            .native
            .get_or_insert_with(|| create_view(webview, mtm))
            .view
    }

    fn apply(&mut self, webview: &NSView, mtm: MainThreadMarker, change: Change) {
        match change {
            Change::Show { path, frame } => {
                let url = file_url(&path);
                let view = self.ensure_view(webview, mtm);
                // SAFETY: opens the file read-only; a file that isn't a PDF leaves the view empty.
                unsafe {
                    let document = PDFDocument::initWithURL(PDFDocument::alloc(), &url);
                    view.setAutoScales(true);
                    view.setDocument(document.as_deref());
                }
                self.frame = frame;
                self.shown = true;
                self.fresh = true;
            }
            Change::Move(frame) => self.frame = frame,
            Change::Hide => {
                self.shown = false;
                if let Some(NativeView { view, .. }) = &self.native {
                    // SAFETY: clearing the document on the main thread.
                    unsafe { view.setDocument(None) };
                }
            }
            Change::Cover(covers) => self.covers = covers,
        }
        self.layout(webview);
    }

    fn layout(&mut self, webview: &NSView) {
        let Some(NativeView { view, .. }) = &self.native else {
            return;
        };
        let visible =
            self.shown && !self.covers.hidden && self.frame.width > 0.0 && self.frame.height > 0.0;
        view.setHidden(!visible);
        if !visible {
            return;
        }
        if !self.fresh {
            keep_zoom(view);
        }
        view.setFrame(native_frame(webview, self.frame));
        if self.fresh {
            // SAFETY: a setter, called on the main thread; fits the new document to its first frame.
            unsafe { view.setAutoScales(true) };
            self.fresh = false;
        }
        self.apply_covers(view, webview);
    }

    /// Cuts the overlays out of the view and lets their clicks through.
    fn apply_covers(&self, view: &PreviewView, webview: &NSView) {
        let holes: Vec<(NSRect, f64)> = self
            .covers
            .holes
            .iter()
            .map(|hole| (native_frame(webview, hole.frame), hole.radius))
            .collect();
        cut_out(view, &holes);
        *view.ivars().borrow_mut() = PassThrough {
            holes: holes.into_iter().map(|(rect, _)| rect).collect(),
            click_through: self.covers.click_through,
        };
    }
}
fn superview(view: &NSView) -> Option<Retained<NSView>> {
    // SAFETY: a getter, called on the main thread.
    unsafe { view.superview() }
}
fn on_main(
    window: &WebviewWindow,
    f: impl FnOnce(&tauri::webview::PlatformWebview) + Send + 'static,
) -> AppResult<()> {
    window
        .with_webview(move |platform| f(&platform))
        .map_err(|e| {
            AppError::Internal(crate::tr!(
                "Couldn't reach the window for the PDF preview: {e}",
                "Das Fenster für die PDF-Vorschau war nicht erreichbar: {e}"
            ))
        })
}

/// Whether the preview is on screen now, asked on the main thread.
pub fn visible(window: &WebviewWindow) -> AppResult<bool> {
    let (tx, rx) = std::sync::mpsc::channel();
    on_main(window, move |_| {
        let visible = PREVIEW.with(|preview| {
            let preview = preview.borrow();
            preview.native.as_ref().is_some_and(|n| !n.view.isHidden())
        });
        let _ = tx.send(visible);
    })?;
    rx.recv_timeout(std::time::Duration::from_secs(2))
        .map_err(|_| {
            AppError::Internal(crate::tr!(
                "The window didn't answer about the PDF preview",
                "Das Fenster hat zur PDF-Vorschau nicht geantwortet"
            ))
        })
}

/// Applies `change` on the main thread.
pub fn apply(window: &WebviewWindow, change: Change) -> AppResult<()> {
    on_main(window, move |platform| {
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        // SAFETY: on macOS `inner` is the window's WKWebView, an NSView that lives as long as the window.
        let Some(webview) = (unsafe { platform.inner().cast::<NSView>().as_ref() }) else {
            return;
        };
        PREVIEW.with(|preview| preview.borrow_mut().apply(webview, mtm, change));
    })
}
