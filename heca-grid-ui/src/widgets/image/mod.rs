//! A local image in any layout. File I/O and decoding belong to the shared asset loader.

use crate::builders::IntoChildren as _;
use crate::builders::LayoutExt;
pub use crate::image::ImageFit;
use crate::image::{ImageData, ImageHandle, ImageSource};
use crate::{Base, Color, Component};
use heca_reactive::{Signal, SignalGet, SignalUpdate, signal};
use std::{path::PathBuf, sync::Arc};

mod picture;
mod slot;
use picture::Picture;
use slot::slot;

/// Observable loading state. Errors remain available even when a fallback is shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImageState {
    /// No picture to show: the image was given none. Its fallback shows, as for a failed load.
    Empty,
    Loading,
    Ready {
        width: u32,
        height: u32,
    },
    Failed(String),
}

/// Shared image widget for inline SVG or local SVG/PNG/JPEG/GIF/WebP/BMP files.
/// Animated files show their first frame. Layout builders size the box; `fit` sizes its picture.
pub struct Image {
    base: Base,
    source: Signal<Option<ImageSource>>,
    root: PathBuf,
    requested: Option<ImageSource>,
    handle: Option<ImageHandle>,
    image: Signal<Option<Arc<ImageData>>>,
    state: Signal<ImageState>,
    fit: Signal<ImageFit>,
    color: Signal<Option<Color>>,
    alt: String,
}

#[heca_grid_ui_macros::props]
impl Image {
    /// **An image with no picture yet** — say which with [`src`](Self::src); until then its
    /// [`fallback`](Self::fallback) shows. `Image::from(source)` starts from one.
    ///
    /// ```ignore
    /// Image::from(ImageSource::file("assets/preview.png"))
    /// Image::new().src(logo).fallback(Icon::new(program))   // logo: Option<ImageSource>, live
    /// ```
    pub fn new() -> Self {
        let image = signal(None);
        let fit = signal(ImageFit::default());
        let color = signal(None);
        let mut base =
            Base::container().child(crate::WidgetModel::new(Picture::new(image, fit, color)));
        // A new source is loaded at the next layout; a finished load asks for that layout itself
        // (`Base::layout_wake`). Nothing checks either every frame.
        let source = signal(None);
        base.relayout_on(source);
        Self {
            base,
            source,
            root: std::env::current_dir().unwrap_or_default(),
            requested: None,
            handle: None,
            image,
            state: signal(ImageState::Empty),
            fit,
            color,
            alt: String::new(),
        }
        .direction(crate::style::Direction::Column)
    }

    /// **The picture — the image's one door for it**: a source (`ImageSource::file(path)`,
    /// `ImageSource::svg(text)`, `ImageSource::bytes(data)`; a plain text is a path), `None` for no
    /// picture (the [`fallback`](Self::fallback) shows), or a value that changes (a `Signal`, a
    /// `Memo`, a function reading signals), loaded again in place when it does. A description
    /// brings a path, or inline content as a `data:` URL, as HTML's `src` does
    /// ([`ImageSource::from_text`]). The same door as [`Avatar::src`](super::Avatar::src).
    ///
    /// ```ignore
    /// Image::new().src("assets/preview.png")
    /// let logo = signal(None::<ImageSource>);   // later: logo.set(Some(ImageSource::file(path)))
    /// Image::new().src(logo).fallback(Icon::new(Glyph::Robot))
    /// ```
    ///
    /// HTML `<img src>`.
    #[heca_grid_ui_macros::prop]
    pub fn src(mut self, picture: impl crate::builders::IntoLive<Option<ImageSource>>) -> Self {
        picture.into_live().layout_in(self.source, &mut self.base);
        self
    }

    /// Resolve relative filenames against this explicit directory, such as a plugin package root.
    #[heca_grid_ui_macros::prop]
    pub fn asset_root(mut self, root: impl Into<String>) -> Self {
        self.root = self.root.join(root.into());
        self
    }

    /// Contain (default), cover or stretch the picture inside its laid-out box.
    #[heca_grid_ui_macros::prop]
    pub fn fit(self, fit: ImageFit) -> Self {
        self.fit.set(fit);
        self
    }

    /// CSS `currentColor` for SVGs; unset inherits the enclosing control or theme foreground.
    /// Bitmap pixels and explicit SVG brand colours are preserved.
    #[heca_grid_ui_macros::prop]
    pub fn color(self, color: Color) -> Self {
        self.color.set(Some(color));
        self
    }

    /// Accessible description, also used as the image's identity in the widget tree.
    #[heca_grid_ui_macros::prop]
    pub fn alt(mut self, alt: impl Into<String>) -> Self {
        self.alt = alt.into();
        self
    }

    /// A composable loading view. Hidden after the request settles.
    #[heca_grid_ui_macros::host_only("described images use a child with slot=loading")]
    pub fn placeholder(mut self, view: impl crate::builders::IntoComponent) -> Self {
        slot(view, false, self.state).attach(&mut self.base);
        self
    }

    /// A composable error view. [`on_state`](Self::on_state) is still told the error.
    #[heca_grid_ui_macros::host_only("described images use a child with slot=error")]
    pub fn fallback(mut self, view: impl crate::builders::IntoComponent) -> Self {
        slot(view, true, self.state).attach(&mut self.base);
        self
    }

    /// **What to do when the picture loads or fails** — told each new [`ImageState`] on the UI
    /// thread (to say a configured error message, to log a failed file). A picture that follows a
    /// value says so with [`src`](Self::src).
    ///
    /// HTML `<img onload onerror>`.
    #[heca_grid_ui_macros::host_only("behaviour crosses as an Intent, never a callback")]
    pub fn on_state(mut self, f: impl Fn(&ImageState) + 'static) -> Self {
        let state = self.state;
        self.base
            .on_change::<Self, ImageState>(move || state.get(), move |_, now| f(&now));
        self
    }

    fn refresh(&mut self) {
        // No picture: nothing to load, and the fallback shows.
        let Some(source) = self.source.get_untracked() else {
            self.requested = None;
            self.handle = None;
            if self.image.get_untracked().is_some() {
                self.image.set(None);
            }
            if self.state.get_untracked() != ImageState::Empty {
                self.state.set(ImageState::Empty);
                self.base.mark_needs_layout();
            }
            return;
        };
        let source = source.relative_to(&self.root);
        if self.requested.as_ref() != Some(&source) {
            self.requested = Some(source.clone());
            self.handle = Some(source.load(self.base.layout_wake()));
            self.image.set(None);
            self.state.set(ImageState::Loading);
            self.base.mark_needs_layout();
        }
        let next = self.handle.as_ref().and_then(ImageHandle::result);
        let state = match next {
            None => ImageState::Loading,
            Some(Ok(image)) => {
                let state = ImageState::Ready {
                    width: image.width,
                    height: image.height,
                };
                if self
                    .image
                    .get_untracked()
                    .as_ref()
                    .is_none_or(|previous| !Arc::ptr_eq(previous, &image))
                {
                    self.image.set(Some(image));
                }
                state
            }
            Some(Err(error)) => ImageState::Failed(error.to_string()),
        };
        if self.state.get_untracked() != state {
            self.state.set(state.clone());
            self.base.mark_needs_layout();
        }
    }
}

/// `Image::from(source)` — an image that starts from a picture (D34).
impl From<ImageSource> for Image {
    fn from(source: ImageSource) -> Self {
        let image = Self::new();
        image.source.set(Some(source));
        image
    }
}

impl Default for Image {
    fn default() -> Self {
        Self::new()
    }
}

impl Component for Image {
    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }
    fn remeasure(&mut self) {
        self.refresh();
    }
    fn text_summary(&self) -> Option<String> {
        (!self.alt.is_empty()).then(|| self.alt.clone())
    }
}

#[cfg(test)]
mod src_tests {
    use super::*;
    use heca_reactive::{SignalGet, SignalUpdate, signal};

    /// The image's source follows the value it was given, as the value changes.
    #[test]
    fn the_source_follows_the_value_it_was_given() {
        let shown = signal(ImageSource::bytes(b"<svg/>".to_vec()));
        let image = Image::new().src(move || Some(shown.get()));
        assert_eq!(image.source.get_untracked(), Some(shown.get_untracked()));
        shown.set(ImageSource::file("logo.svg"));
        assert_eq!(
            image.source.get_untracked(),
            Some(ImageSource::file("logo.svg"))
        );
    }

    /// **A text is a file, unless it says it is the content** — `data:…,` is the picture itself,
    /// its escapes read back; anything else is a path; base64 is not read.
    #[test]
    fn a_text_is_a_file_unless_it_is_a_data_url() {
        assert_eq!(
            ImageSource::from_text("icons/a.svg"),
            Some(ImageSource::file("icons/a.svg"))
        );
        assert_eq!(
            ImageSource::from_text("data:image/svg+xml,<svg fill='%23fff'/>"),
            Some(ImageSource::svg("<svg fill='#fff'/>"))
        );
        assert_eq!(
            ImageSource::from_text("data:image/svg+xml;base64,PHN2Zy8+"),
            Some(ImageSource::svg("<svg/>")),
            "base64, as most tools write it"
        );
        assert_eq!(
            ImageSource::from_text("data:image/png;base64,!!"),
            None,
            "unreadable: refused"
        );
        assert_eq!(
            ImageSource::from_text("data:image/svg+xml"),
            None,
            "no content: refused"
        );
    }

    /// **In Rust a text is a file** — inline content is said by its type, so `src("data:…")` is
    /// not a second way to write `ImageSource::svg`.
    #[test]
    fn a_text_given_in_rust_is_always_a_file() {
        let image = Image::new().src("data:image/svg+xml,<svg/>");
        assert_eq!(
            image.source.get_untracked(),
            Some(ImageSource::file("data:image/svg+xml,<svg/>"))
        );
    }

    /// **A description reaches the picture through `src`, the native door** — no second builder.
    #[test]
    fn a_description_sets_the_picture_through_src() {
        use crate::prop::{PropInput, SetProp as _};
        let image = Image::new().set_prop("src", &PropInput::Text("logo.svg".into()));
        assert_eq!(
            image.source.get_untracked(),
            Some(ImageSource::file("logo.svg"))
        );
    }
}
