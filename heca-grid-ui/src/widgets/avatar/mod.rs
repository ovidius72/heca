//! [`Avatar`] — **a small tile that stands for someone or something**: a name's first letter, or a
//! picture, on a coloured box, with an optional ring round it.
//!
//! ```text
//!  ┏━━━┓
//!  ┃ B ┃      ← the letter (or a picture) on the fill; the ring is the box's edge
//!  ┗━━━┛
//! ```
//!
//! It is what a list shows for a person, a room, a project or a program, and it knows nothing about
//! any of them. The caller gives it meaning: the fill can say what kind of thing it is, the ring how
//! it is doing, the picture what it is (a program's logo, a person's photo).
//!
//! ```ignore
//! Avatar::new("bob")
//!     .tint(Tone::Muted)                       // the fill (default: the accent)
//!     .outline(Tone::Warning)                  // an edge in a tone of its own
//!     .size(WidgetSize::Caption)               // the letter and picture follow the size variant
//!
//! Avatar::new("claude")
//!     .src(logo)                               // a Signal or Memo: the picture when there is one
//!     .outline(doing)                          // a Signal or Memo: follows it, in place
//! ```
//!
//! **What it owns:** the box — fill and ring are theme tones, the corner radius and ring width are
//! the theme's, all read at paint, so a theme reload restyles it; the letter, written in the
//! theme's colour for that fill (`on(..)`) so it reads on any fill; and the size: a square as big as
//! a line of text, the same with the letter or a picture. **What the caller owns:** the tones it picks and the signals it hands in — a ring or a
//! picture that follows a value changes the tile in place, with no rebuild.
//!
//! Why this is a widget: a tile with a letter was drawn by hand at call sites (a `Surface` with a
//! fill, a radius and a padding). It is not about any one list, so it belongs here, where any list
//! can use it.

use crate::Tone;
use crate::builders::{LayoutExt, StyleExt};
use crate::color::Color;
use crate::component::{Base, Component, PaintCx, area};
use crate::component::{Edge, Outline};
use crate::font::MONO_LINE_RATIO;
use crate::image::ImageSource;
use crate::style::Length;
use heca_reactive::{Signal, SignalGet, signal};

/// The tile's two parts, each with its own name, one shown at a time: the letter, or the picture.
const LETTER: &str = "letter";
const PICTURE: &str = "picture";

mod parts;
use parts::parts;

/// A letter or a picture on a coloured box, with an optional ring — see the module docs.
pub struct Avatar {
    base: Base,
    /// The fill's tone, resolved against the theme at paint.
    tint: Tone,
    /// The ring's tone; `None` draws no ring. A signal, so a host changes it in place.
    ring: Signal<Option<Tone>>,
    /// The picture; `None` shows the letter. A signal, so a host changes it in place.
    picture: Signal<Option<ImageSource>>,
}

#[heca_grid_ui_macros::props]
impl Avatar {
    /// The tile for `name`: its first letter, upper-cased, on the theme's accent. An empty name
    /// shows an empty tile.
    pub fn new(name: impl AsRef<str>) -> Self {
        let picture: Signal<Option<ImageSource>> = signal(None);
        let base = Base::container()
            .outline(Outline::of(Edge::Theme))
            .radius(heca_theme::RadiusToken::CONTROL)
            .child(crate::WidgetModel::new(parts(name.as_ref(), picture)));
        // **It never gives way**, like a `StatusDot`: squeezing a tile only crushes its letter, and
        // it is already the smallest thing on a row. Text beside it is what cuts.
        // **A square as big as a line of text**, whatever it shows: the letter sits in the middle
        // and a picture fills it, so neither a loaded image's own size nor a larger font can make
        // the tile claim more room than it draws.
        let side = Length::Em(MONO_LINE_RATIO);
        Self {
            base,
            tint: Tone::Accent,
            ring: signal(None),
            picture,
        }
        .width(side)
        .height(side)
        .shrink(0.0)
    }

    /// **The fill**, in a theme tone — resolved at paint, so a theme reload restyles it. Use it for
    /// what kind of thing the tile stands for. Default: [`Tone::Accent`]. The same name as
    /// [`Keycap::tint`](super::Keycap::tint), SwiftUI's `.tint`.
    #[heca_grid_ui_macros::prop]
    pub fn tint(mut self, tone: Tone) -> Self {
        self.tint = tone;
        self
    }

    /// **A ring round the tile**, in a theme tone — the box's edge, as wide as the theme's border.
    /// Use it for a second fact the fill does not carry (how the thing is doing). Takes a tone, or
    /// `None` for no ring, fixed or live (a `Signal`, a `Memo`): a live one changes the ring in
    /// place. Default: no ring.
    ///
    /// ```ignore
    /// Avatar::new("bob").outline(Tone::Warning)
    /// Avatar::new("bob").outline(report.tone())   // a Memo<Option<Tone>> the host keeps
    /// ```
    ///
    /// No DOM word for it; the nearest is CSS `outline`, a line drawn around the box.
    #[heca_grid_ui_macros::prop]
    pub fn outline(mut self, tone: impl crate::builders::IntoLive<Option<crate::Tone>>) -> Self {
        tone.into_live().paint_in(self.ring, &mut self.base);
        self
    }

    /// **A picture instead of the letter** — an image file path or source, or `None` for the letter,
    /// fixed or live (a `Signal`, a `Memo`): a live one changes the tile in place. It fills the tile
    /// as the letter does. Default: the letter.
    ///
    /// ```ignore
    /// Avatar::new("claude").src("icons/claude.svg")
    /// Avatar::new("bob").src(report.picture())      // a Memo<Option<ImageSource>> the host keeps
    /// ```
    ///
    /// HTML `<img src>`.
    #[heca_grid_ui_macros::prop]
    pub fn src(
        mut self,
        picture: impl crate::builders::IntoLive<Option<crate::image::ImageSource>>,
    ) -> Self {
        picture.into_live().paint_in(self.picture, &mut self.base);
        self
    }
}

impl Component for Avatar {
    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    /// The letter — what a reader and a screen reader take the tile to be.
    fn text_summary(&self) -> Option<String> {
        self.base
            .children
            .iter()
            .find_map(|part| area(part.as_ref(), LETTER))
            .and_then(|letter| letter.text_summary())
    }

    fn paint(&self, cx: &mut PaintCx) {
        let (fill, ring, radius) = {
            let theme = cx.theme();
            let ring = self.ring.get_untracked().map(|tone| tone.resolve(theme));
            (self.fill(theme), ring, self.base.corner(theme))
        };
        let ring = ring.and_then(|ring| cx.edge(&self.base, Edge::Theme, ring));
        cx.rect(self.base.bounds, fill, ring, radius, None);
    }

    /// The letter is written in the colour that reads on this fill — the theme's `on(..)`, as a
    /// filled `Button` writes its label — not the page's text colour, which on a light fill (the
    /// accent) left a white letter on light blue.
    fn around_children(&self, cx: &mut PaintCx, children: &mut dyn FnMut(&mut PaintCx)) {
        let ink = {
            let theme = cx.theme();
            theme.colors.on(self.fill(theme))
        };
        cx.with_content_color(ink, children);
    }
}

impl Avatar {
    /// The tile's fill — the letter's background. A picture is its own tile and covers nothing.
    fn fill(&self, theme: &crate::theme::Theme) -> Color {
        match self.picture.get_untracked() {
            Some(_) => Color::TRANSPARENT,
            None => self.tint.resolve(theme),
        }
    }
}

impl LayoutExt for Avatar {}
impl StyleExt for Avatar {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::builders::{Parent, PlaceExt};
    use crate::scene::{DrawCommand, Scene};
    use crate::style::WidgetSize;
    use crate::widgets::{Flex, Label};
    use crate::{LayoutEngine, Size};
    use heca_reactive::SignalUpdate;

    fn laid(avatar: Avatar) -> Flex {
        let mut root = Flex::row()
            .width(300.0)
            .height(40.0)
            .align("center")
            .child(avatar.size(WidgetSize::Caption).area("avatar"))
            .child(Label::new("bob").grow(1.0))
            .child(Label::new("W"));
        LayoutEngine::new().compute(&mut root, Size::new(300.0, 40.0));
        root
    }

    fn shown(root: &Flex, part: &str) -> bool {
        area(root, part).is_some_and(|p| !p.base().style.layout.hidden)
    }

    #[test]
    fn the_tile_shows_the_upper_cased_first_letter_or_nothing() {
        assert_eq!(parts::initial("pi"), "P");
        assert_eq!(parts::initial("élan"), "É");
        assert_eq!(parts::initial(""), "");
        assert_eq!(Avatar::new("bob").text_summary().as_deref(), Some("B"));
    }

    /// The ring follows the value it was given, and `ring(..)` sets a fixed one.
    #[test]
    fn the_ring_follows_its_signal() {
        let ring = signal(None);
        let avatar = Avatar::new("bob").outline(ring);
        assert_eq!(avatar.ring.get_untracked(), None);
        ring.set(Some(Tone::Warning));
        assert_eq!(avatar.ring.get_untracked(), Some(Tone::Warning));
        let fixed = Avatar::new("bob").outline(Tone::Success);
        assert_eq!(fixed.ring.get_untracked(), Some(Tone::Success));
    }

    /// The picture follows its signal in place: shown while there is one, the letter otherwise —
    /// and it is the same tile throughout.
    #[test]
    fn the_picture_follows_its_signal_in_place() {
        let picture = signal(None);
        let mut root = laid(Avatar::new("bob").src(picture));
        assert!(
            shown(&root, LETTER) && !shown(&root, PICTURE),
            "the letter first"
        );
        picture.set(Some(ImageSource::bytes(b"<svg/>".to_vec())));
        LayoutEngine::new().compute(&mut root, Size::new(300.0, 40.0));
        assert!(
            !shown(&root, LETTER) && shown(&root, PICTURE),
            "then the picture"
        );
        picture.set(None);
        LayoutEngine::new().compute(&mut root, Size::new(300.0, 40.0));
        assert!(shown(&root, LETTER), "the letter again");
    }

    /// The tile is the same size with its letter and with a picture — a square as big as a line of
    /// text — so a logo arriving neither widens the tile nor sits in a corner of it.
    #[test]
    fn the_tile_is_the_same_square_with_a_letter_or_a_picture() {
        let picture = signal(None);
        let mut root = laid(Avatar::new("bob").src(picture));
        let tile = |root: &Flex| area(root, "avatar").expect("the avatar").base().bounds;
        let with_letter = tile(&root);
        picture.set(Some(ImageSource::bytes(b"<svg/>".to_vec())));
        LayoutEngine::new().compute(&mut root, Size::new(300.0, 40.0));
        let with_picture = tile(&root);
        assert_eq!(with_letter.size, with_picture.size, "same size either way");
        // A square to the pixel: a label rounds its line to whole pixels, an `em` length does not.
        assert!(
            (with_letter.size.w - with_letter.size.h).abs() <= 1.0,
            "a square: {with_letter:?}"
        );
        // Inside the tile's border, which is part of the tile (`box-sizing: border-box`).
        let border = f64::from(
            area(&root, "avatar")
                .expect("the avatar")
                .base()
                .border_width(&crate::theme::Theme::default().colors),
        );
        let shown = area(&root, PICTURE).expect("the picture").base().bounds;
        assert_eq!(
            (shown.size.w, shown.size.h),
            (
                with_picture.size.w - 2.0 * border,
                with_picture.size.h - 2.0 * border
            ),
            "the picture fills the tile inside its border"
        );
        // With a picture the tile paints no fill under it: a logo is its own tile.
        let theme = crate::theme::Theme::default();
        let mut scene = Scene::new();
        crate::component::paint_widget(&root, &mut PaintCx::new(&mut scene, &theme));
        let accent = Tone::Accent.resolve(&theme);
        assert!(
            !scene
                .iter()
                .any(|command| matches!(command, DrawCommand::Rect(rect) if rect.fill == accent)),
            "no fill under the picture"
        );
    }

    /// In a row too narrow for everything, the tile keeps its size; the text beside it gives way.
    #[test]
    fn the_tile_never_gives_way() {
        let mut root = Flex::row()
            .width(40.0)
            .height(40.0)
            .child(Avatar::new("bob").size(WidgetSize::Caption).area("avatar"))
            .child(Label::new("a-long-name-that-cannot-fit").grow(1.0));
        LayoutEngine::new().compute(&mut root, Size::new(40.0, 40.0));
        let tile = area(&root, "avatar").expect("the avatar").base().bounds;
        let letter = area(&root, LETTER).expect("the letter").base().bounds;
        assert!(
            tile.size.w + 0.5 >= letter.size.w,
            "{tile:?} squeezed under {letter:?}"
        );
    }

    /// The letter sits in the middle of the tile.
    #[test]
    fn the_letter_sits_in_the_middle_of_the_tile() {
        let root = laid(Avatar::new("bob"));
        let letter = area(&root, LETTER).expect("the letter").base().bounds;
        let tile = area(&root, "avatar").expect("the avatar").base().bounds;
        let middle =
            |r: heca_core::layout::Rectangle| (r.loc.x + r.size.w / 2.0, r.loc.y + r.size.h / 2.0);
        let ((lx, ly), (tx, ty)) = (middle(letter), middle(tile));
        assert!(
            (lx - tx).abs() <= 1.0 && (ly - ty).abs() <= 1.0,
            "{letter:?} in {tile:?}"
        );
    }

    /// The letter is written in the colour that reads on the fill (`theme.colors.on(fill)`), not
    /// the page's text colour — a white letter on the light accent could not be read.
    #[test]
    fn the_letter_is_written_in_the_colour_that_reads_on_the_fill() {
        let theme = crate::theme::Theme::default();
        for tone in [Tone::Accent, Tone::Muted, Tone::Success] {
            let root = laid(Avatar::new("bob").tint(tone));
            let mut scene = Scene::new();
            crate::component::paint_widget(&root, &mut PaintCx::new(&mut scene, &theme));
            let ink = scene
                .iter()
                .find_map(|command| match command {
                    DrawCommand::Text(text) if text.text == "B" => Some(text.color),
                    _ => None,
                })
                .expect("the letter is drawn");
            assert_eq!(ink, theme.colors.on(tone.resolve(&theme)), "{tone:?}");
        }
    }
}
