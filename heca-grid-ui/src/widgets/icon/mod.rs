//! [`Icon`] — a single glyph from the embedded **Phosphor Duotone** icon font.
//!
//! Duotone glyphs render as **two stacked layers**: a *secondary* background
//! layer (Phosphor's `:before` codepoint, drawn dimmed) and a *primary*
//! foreground layer (the next codepoint, full strength) overlaid at the same
//! spot. The widget emits both runs via [`PaintCx::icon`](crate::component::PaintCx::icon),
//! shaped with the icon family.
//!
//! Colors are **theme/config-driven**, never baked in. With no explicit
//! [`color`](Icon::color) the primary layer takes the
//! [content color](crate::component::PaintCx::with_content_color) inherited from an enclosing
//! control — so an icon composed inside a [`Button`](super::Button) tints with that button's
//! hover/disabled state — falling back to the theme foreground when there is none. The secondary
//! layer follows the primary at the theme's
//! [`icon_secondary_alpha`](heca_theme::Theme::icon_secondary_alpha) unless set via
//! [`secondary_color`](Icon::secondary_color). Only the font *bytes* are static (embedded); the
//! look is configurable.

use crate::builders::LayoutExt as _;
use crate::color::Color;
use crate::component::{Base, Component, PaintCx};
use crate::layout::metrics;
use crate::scene::Glow;
use crate::style::Length;
use crate::style::SpaceExt as _;
use heca_reactive::{Signal, SignalGet, signal};

/// Offset from a duotone glyph's secondary (`:before`) codepoint to its primary
/// (`:after`) layer — Phosphor pairs them consecutively.
const PRIMARY_OFFSET: u32 = 1;

/// A curated set of Phosphor icons, by name. Each value is the **secondary**
/// (`:before`) codepoint; the primary layer is `secondary + 1`. Iterate
/// [`Glyph::ALL`] for the whole set (e.g. to render an icon gallery).
#[derive(Debug, Clone, Copy, PartialEq, Eq, heca_grid_ui_macros::PropName)]
pub enum Glyph {
    Folder,
    FolderOpen,
    File,
    FileCode,
    GitBranch,
    GitCommit,
    GitMerge,
    GitPullRequest,
    Terminal,
    Gear,
    Search,
    Close,
    Check,
    CheckCircle,
    ChatCircleDots,
    /// An hourglass — "waiting for you", an agent that has finished its part and waits for input.
    Hourglass,
    /// A bell — a program in a pane rang the terminal bell (`\a`) to ask for attention.
    Bell,
    Lock,
    CaretRight,
    /// Left chevron — "collapse this row" / "out to the parent", the mirror of
    /// [`CaretRight`](Glyph::CaretRight). Inferred codepoint (`0xe138`): Phosphor lays the caret
    /// family out alphabetically two codepoints apart (`caret-down` `0xe136`, `caret-left`,
    /// `caret-right` `0xe13a`, `caret-up` `0xe13c`), so this is the slot between down and right —
    /// confirm visually in the showcase glyph grid, as [`CaretUp`](Glyph::CaretUp) also asks.
    CaretLeft,
    CaretDown,
    /// Up chevron — the polished form of the macOS Control symbol (`⌃`), used to render a
    /// button's `Ctrl` accelerator. Inferred codepoint (`0xe13c`) — confirm visually in the
    /// showcase glyph grid.
    CaretUp,
    Play,
    Pause,
    Stop,
    Warning,
    WarningCircle,
    Info,
    Circle,
    Lightning,
    List,
    Sidebar,
    DotsThreeVertical,
    /// Three dots in a row — "more actions", the mark a list row's ⋯ wears.
    DotsThree,
    ArrowRight,
    ArrowLineLeft,
    ArrowLineRight,
    Plus,
    Minus,
    SquareSplitVertical,
    XSquare,
    FrameCorners,
    Cards,
    // Action-menu / pane-header glyphs (Phosphor names differ from these enum names;
    // see `secondary()` for the mapping). Added for the context-menu + button action icons.
    Pencil,
    NotePencil,
    Backspace,
    Trash,
    /// A clipboard with lines of text — "paste".
    ClipboardText,
    /// A clock with an arrow turning back — a session, something to come back to.
    ClockCounterClockwise,
    XCircle,
    PlusCircle,
    FolderSimpleMinus,
    FolderSimplePlus,
    StackPlus,
    StackMinus,
    ColumnsPlusLeft,
    ColumnsPlusRight,
    SquareHalf,
    SquareSplitHorizontal,
    SquareHalfBottom,
}

#[heca_grid_ui_macros::props]
impl Glyph {
    /// **The glyph's name** — its stable, plugin-facing spelling (`"trash"`, `"git_branch"`).
    ///
    /// One source for two readers that had drifted apart: a described node names its icon by this
    /// string, and [`Icon`] reports it as its accessible name so an icon-only control HAS an
    /// identity (`Component::text_summary`). Only `Label`, `Badge`, `BadgeButton` and `Tag` supplied
    /// one before, so every icon-only button — a pane-header action, a rail cell, a close button —
    /// resolved to no identity at all, and nothing about it could be remembered: not a hint letter,
    /// not a cursor position.
    ///
    /// **Exhaustive on purpose.** A new glyph does not compile until it is named here, which is what
    /// keeps this in step with [`Glyph::ALL`]. The host-side name→glyph map was a hand-written
    /// SUBSET and had fallen 16 glyphs behind — `caret_left`, `pencil`, `x_circle`,
    /// `folder_simple_plus` and the rest were unreachable from a description, silently rendering
    /// nothing.
    pub fn name(&self) -> &'static str {
        match self {
            Glyph::Folder => "folder",
            Glyph::FolderOpen => "folder_open",
            Glyph::File => "file",
            Glyph::FileCode => "file_code",
            Glyph::GitBranch => "git_branch",
            Glyph::GitCommit => "git_commit",
            Glyph::GitMerge => "git_merge",
            Glyph::GitPullRequest => "git_pull_request",
            Glyph::Terminal => "terminal",
            Glyph::Gear => "gear",
            Glyph::Search => "search",
            Glyph::Close => "close",
            Glyph::Check => "check",
            Glyph::CheckCircle => "check_circle",
            Glyph::ChatCircleDots => "chat_circle_dots",
            Glyph::Hourglass => "hourglass",
            Glyph::Bell => "bell",
            Glyph::Lock => "lock",
            Glyph::CaretRight => "caret_right",
            Glyph::CaretLeft => "caret_left",
            Glyph::CaretDown => "caret_down",
            Glyph::CaretUp => "caret_up",
            Glyph::Play => "play",
            Glyph::Pause => "pause",
            Glyph::Stop => "stop",
            Glyph::Warning => "warning",
            Glyph::WarningCircle => "warning_circle",
            Glyph::Info => "info",
            Glyph::Circle => "circle",
            Glyph::Lightning => "lightning",
            Glyph::List => "list",
            Glyph::Sidebar => "sidebar",
            Glyph::DotsThreeVertical => "dots_three_vertical",
            Glyph::DotsThree => "dots_three",
            Glyph::ArrowRight => "arrow_right",
            Glyph::ArrowLineLeft => "arrow_line_left",
            Glyph::ArrowLineRight => "arrow_line_right",
            Glyph::Plus => "plus",
            Glyph::Minus => "minus",
            Glyph::SquareSplitVertical => "square_split_vertical",
            Glyph::XSquare => "x_square",
            Glyph::FrameCorners => "frame_corners",
            Glyph::Cards => "cards",
            Glyph::Pencil => "pencil",
            Glyph::NotePencil => "note_pencil",
            Glyph::Backspace => "backspace",
            Glyph::Trash => "trash",
            Glyph::ClipboardText => "clipboard_text",
            Glyph::ClockCounterClockwise => "clock_counter_clockwise",
            Glyph::XCircle => "x_circle",
            Glyph::PlusCircle => "plus_circle",
            Glyph::FolderSimpleMinus => "folder_simple_minus",
            Glyph::FolderSimplePlus => "folder_simple_plus",
            Glyph::StackPlus => "stack_plus",
            Glyph::StackMinus => "stack_minus",
            Glyph::ColumnsPlusLeft => "columns_plus_left",
            Glyph::ColumnsPlusRight => "columns_plus_right",
            Glyph::SquareHalf => "square_half",
            Glyph::SquareSplitHorizontal => "square_split_horizontal",
            Glyph::SquareHalfBottom => "square_half_bottom",
        }
    }

    /// Every curated glyph, in enum order — the single enumerable source of the icon
    /// set. Rust can't iterate enum variants without a macro/dependency, so this list
    /// is the one place they're collected (a unit test asserts it stays complete). Use
    /// it to render a full gallery or document the set; `secondary()` gives each one's
    /// codepoint.
    pub const ALL: &'static [Glyph] = &[
        Glyph::Folder,
        Glyph::FolderOpen,
        Glyph::File,
        Glyph::FileCode,
        Glyph::GitBranch,
        Glyph::GitCommit,
        Glyph::GitMerge,
        Glyph::GitPullRequest,
        Glyph::Terminal,
        Glyph::Gear,
        Glyph::Search,
        Glyph::Close,
        Glyph::Check,
        Glyph::CheckCircle,
        Glyph::ChatCircleDots,
        Glyph::Hourglass,
        Glyph::Bell,
        Glyph::Lock,
        Glyph::CaretRight,
        Glyph::CaretLeft,
        Glyph::CaretDown,
        Glyph::CaretUp,
        Glyph::Play,
        Glyph::Pause,
        Glyph::Stop,
        Glyph::Warning,
        Glyph::WarningCircle,
        Glyph::Info,
        Glyph::Circle,
        Glyph::Lightning,
        Glyph::List,
        Glyph::Sidebar,
        Glyph::DotsThreeVertical,
        Glyph::DotsThree,
        Glyph::ArrowRight,
        Glyph::ArrowLineLeft,
        Glyph::ArrowLineRight,
        Glyph::Plus,
        Glyph::Minus,
        Glyph::SquareSplitVertical,
        Glyph::XSquare,
        Glyph::FrameCorners,
        Glyph::Cards,
        Glyph::Pencil,
        Glyph::NotePencil,
        Glyph::Backspace,
        Glyph::Trash,
        Glyph::ClipboardText,
        Glyph::ClockCounterClockwise,
        Glyph::XCircle,
        Glyph::PlusCircle,
        Glyph::FolderSimpleMinus,
        Glyph::FolderSimplePlus,
        Glyph::StackPlus,
        Glyph::StackMinus,
        Glyph::ColumnsPlusLeft,
        Glyph::ColumnsPlusRight,
        Glyph::SquareHalf,
        Glyph::SquareSplitHorizontal,
        Glyph::SquareHalfBottom,
    ];

    /// The secondary-layer (`:before`) codepoint; the primary layer is this `+ 1`.
    #[heca_grid_ui_macros::host_only(
        "carries no value — a property needs one; the equivalent is an explicit setting"
    )]
    const fn secondary(self) -> u32 {
        match self {
            Glyph::Folder => 0xe24a,
            Glyph::FolderOpen => 0xe256,
            Glyph::File => 0xe230,
            Glyph::FileCode => 0xe914,
            Glyph::GitBranch => 0xe278,
            Glyph::GitCommit => 0xe27a,
            Glyph::GitMerge => 0xe280,
            Glyph::GitPullRequest => 0xe282,
            Glyph::Terminal => 0xeae8,
            Glyph::Gear => 0xe272,
            Glyph::Search => 0xe30c,
            Glyph::Close => 0xe4f6,
            Glyph::Check => 0xe182,
            Glyph::CheckCircle => 0xe184,
            Glyph::ChatCircleDots => 0xe16c,
            Glyph::Hourglass => 0xe2b2,
            Glyph::Bell => 0xe0ce,
            Glyph::Lock => 0xe2fa,
            Glyph::CaretRight => 0xe13a,
            Glyph::CaretLeft => 0xe138,
            Glyph::CaretDown => 0xe136,
            Glyph::CaretUp => 0xe13c,
            Glyph::Play => 0xe3d0,
            Glyph::Pause => 0xe39e,
            Glyph::Stop => 0xe46c,
            Glyph::Warning => 0xe4e0,
            Glyph::WarningCircle => 0xe4e2,
            Glyph::Info => 0xe2ce,
            Glyph::Circle => 0xe18a,
            Glyph::Lightning => 0xe2de,
            Glyph::List => 0xe2f0,
            Glyph::Sidebar => 0xec24,
            Glyph::DotsThreeVertical => 0xe208,
            Glyph::DotsThree => 0xe1fe,
            Glyph::ArrowRight => 0xe06c,
            Glyph::ArrowLineLeft => 0xe062,
            Glyph::ArrowLineRight => 0xe064,
            Glyph::Plus => 0xe3d4,
            Glyph::Minus => 0xe32a,
            Glyph::SquareSplitVertical => 0xe874,
            Glyph::XSquare => 0xe4fa,
            Glyph::FrameCorners => 0xe626,
            Glyph::Cards => 0xe0f8,
            // Phosphor Duotone v2.1 `:before` codepoints (verified against the embedded font).
            Glyph::Pencil => 0xe3ae,                // pencil
            Glyph::NotePencil => 0xe34c,            // note-pencil (the "edit" icon)
            Glyph::Backspace => 0xe0ae,             // backspace
            Glyph::Trash => 0xe4a6,                 // trash
            Glyph::ClipboardText => 0xe198,         // clipboard-text
            Glyph::ClockCounterClockwise => 0xe1a0, // clock-counter-clockwise (checked by eye)
            Glyph::XCircle => 0xe4f8,               // x-circle
            Glyph::PlusCircle => 0xe3d6,            // plus-circle
            Glyph::FolderSimpleMinus => 0xe25c,     // folder-simple-minus
            Glyph::FolderSimplePlus => 0xe25e,      // folder-simple-plus
            Glyph::StackPlus => 0xedf6,             // stack-plus
            Glyph::StackMinus => 0xedf4,            // stack-minus
            Glyph::ColumnsPlusLeft => 0xe544,       // columns-plus-left
            Glyph::ColumnsPlusRight => 0xe542,      // columns-plus-right
            Glyph::SquareHalf => 0xe462,            // square-half
            Glyph::SquareSplitHorizontal => 0xe870, // square-split-horizontal
            Glyph::SquareHalfBottom => 0xeb16,      // square-half-bottom
        }
    }

    /// The **primary-layer** character (the full-strength glyph), for callers that
    /// draw a single-layer icon manually via [`PaintCx::icon`](crate::component::PaintCx::icon)
    /// (e.g. command-palette rows). Duotone rendering uses both layers; this is the
    /// foreground one.
    #[heca_grid_ui_macros::host_only(
        "carries no value — a property needs one; the equivalent is an explicit setting"
    )]
    pub fn primary_char(self) -> Option<char> {
        char::from_u32(self.secondary() + PRIMARY_OFFSET)
    }
}

/// A duotone icon glyph. Sizes to a square of the resolved font size (or an
/// explicit [`size`](Icon::size)); colors come from the theme unless overridden.
pub struct Icon {
    base: Base,
    glyph: Signal<Glyph>,
    /// Explicit glyph size (px); otherwise the inherited font size.
    size: Option<crate::style::SizeToken>,
    /// Primary-layer color override (default: theme foreground).
    color: Option<Color>,
    /// Secondary-layer color override (default: primary at theme alpha).
    secondary: Option<Color>,
    /// Opt-in resting halo (see [`Icon::glow`]).
    glow: bool,
}

#[heca_grid_ui_macros::props]
impl Icon {
    /// A new icon for a named [`Glyph`].
    pub fn new(glyph: impl crate::builders::IntoLive<Glyph>) -> Self {
        // The glyph it starts with is the value's own; a value that changes is followed after.
        let glyph = glyph.into_live();
        // A square as tall as the font it inherits, size variant included (CSS `1em`).
        Self {
            base: Base::new(),
            glyph: signal(glyph.now_untracked()),
            size: None,
            color: None,
            glow: false,
            secondary: None,
        }
        .width(Length::Em(1.0))
        .height(Length::Em(1.0))
        // **It never gives way**, as an image keeps its size in CSS: a glyph has no narrower
        // version, so a squeezed icon is a clipped one — a folder or a clock beside a path cut
        // for a narrow sidebar was drawn cut too. The text beside it is what gives way.
        .shrink(0.0)
        .glyph(glyph)
    }

    /// **The glyph to show** — a [`Glyph`], or one that changes (a `Signal<Glyph>`, a
    /// `Memo<Glyph>`, a function reading signals), followed in place with no rebuild.
    ///
    /// ```ignore
    /// Icon::new(Glyph::Circle).glyph(move || line().icon)
    /// ```
    #[heca_grid_ui_macros::host_only(
        "a description names its glyph with the icon's `icon` property; a live glyph is a closure"
    )]
    ///
    /// No DOM word; SwiftUI `Image(systemName:)`.
    ///
    /// No DOM counterpart: an icon font has no attribute for which glyph; Flutter `Icon(icon)`.
    pub fn glyph(mut self, glyph: impl crate::builders::IntoLive<crate::widgets::Glyph>) -> Self {
        // A new glyph fills the same square: drawn again, never re-measured.
        glyph.into_live().paint_in(self.glyph, &mut self.base);
        self
    }

    /// Explicit glyph size (overrides the inherited font size): a step (`Size::Icon`), a theme
    /// measure (`SizeToken::theme(measure!(widgets.dock_frame.rail_icon_size))`) or pixels, read at
    /// every layout. CSS `font-size` on an icon font; Flutter `Icon(size:)`.
    #[heca_grid_ui_macros::prop]
    pub fn size(mut self, size: impl Into<crate::style::SizeToken>) -> Self {
        let size = size.into();
        self.size = Some(size);
        // The box is the glyph's square, at the size given.
        self.width(Length::from(size)).height(Length::from(size))
    }

    /// Primary-layer color (default: theme foreground). The secondary layer
    /// follows it (dimmed) unless set via [`secondary_color`](Icon::secondary_color).
    #[heca_grid_ui_macros::prop]
    pub fn color(mut self, c: Color) -> Self {
        self.color = Some(c);
        self
    }

    /// Explicit secondary-layer color (default: the primary color at the theme's
    /// [`icon_secondary_alpha`](heca_theme::Theme::icon_secondary_alpha)).
    #[heca_grid_ui_macros::prop]
    pub fn secondary_color(mut self, c: Color) -> Self {
        self.secondary = Some(c);
        self
    }

    /// Give the glyph the theme's resting halo (default `false` — flat).
    ///
    /// This is the glyph counterpart of the rest glow every bordered *surface*
    /// carries: it reads `interaction.control_rest_glow` and scales with `glow_size`
    /// exactly as a surface's does, so `glow_size = none` removes it along with every
    /// other halo in the UI.
    ///
    /// It is **opt-in rather than automatic**, because most icons in the app sit
    /// inside a control that is already glowing — a Button's leading icon, a pane
    /// header action — and haloing those too would double the light. Turn it on for a
    /// glyph that stands alone on the background and should still read as lit.
    ///
    /// A glyph inside a control that publishes a content glow (see
    /// [`PaintCx::with_content_glow`](crate::component::PaintCx::with_content_glow))
    /// inherits one without this flag; the flag is the standalone case.
    #[heca_grid_ui_macros::prop]
    pub fn glow(mut self, glow: bool) -> Self {
        self.glow = glow;
        self
    }

    fn glyph_size(&self) -> f32 {
        match self.size {
            // Pixels are pixels; a step or a theme measure is resolved at the icon's own font,
            // variant included. An icon with none takes the font, so it follows the variant.
            Some(size) => size.resolve(self.base.font),
            None => self.base.font,
        }
    }
}

impl Icon {
    /// Only an icon-only control gets the glyph's name. A decorative icon beside
    /// a label must leave that label in charge of the accessible name.
    pub(super) fn into_control(self) -> Base {
        let mut base = Base::new()
            .control(true)
            .child(crate::WidgetModel::new(self));
        base.accessible_name = Some(crate::component::AccessibleName::Glyph);
        base
    }
}

impl Component for Icon {
    fn glyph_summary(&self) -> Option<Glyph> {
        Some(self.glyph.get_untracked())
    }

    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn paint(&self, cx: &mut PaintCx) {
        if !self.base.visible.get_untracked() {
            return;
        }
        let size = self.glyph_size();
        // Own color → the enclosing control's inherited content color → the theme foreground, so a
        // glyph composed inside a control (a Button's leading icon, an accelerator) tracks that
        // control's hover/disabled state. The secondary layer keeps following the primary.
        let primary = self
            .color
            .or_else(|| cx.content_color())
            .unwrap_or_else(|| cx.theme().colors.foreground);
        let secondary = self.secondary.unwrap_or_else(|| {
            let a = (cx.theme().colors.icon_secondary_alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
            primary.with_alpha(a)
        });
        let rect = self.base.bounds;
        let secondary_cp = self.glyph.get_untracked().secondary();

        // Own opt-in → the enclosing control's inherited content glow → flat. Same
        // resolution order as the colour above, for the same reason: a glyph composed
        // inside a control (a `RailCell`'s bare-icon rest state) cannot be reached and
        // styled by that control, so the control publishes and the glyph pulls.
        //
        // The reach is always ours, even on the inherited path: a parent knows it
        // wants the glyph lit, but only the glyph knows how big it is.
        let halo_radius = size * metrics().icon.glow;
        let glow = if self.glow {
            cx.rest_glow(halo_radius)
        } else {
            cx.content_glow().map(|g| Glow {
                radius: halo_radius,
                ..g
            })
        };

        // Secondary (background) layer first, then the primary layer on top. Only the
        // primary carries the halo: haloing both would double the light on every
        // two-layer glyph and cost a second set of taps for no visible gain.
        if let Some(c) = char::from_u32(secondary_cp) {
            cx.icon(rect, &c.to_string(), secondary, size);
        }
        if let Some(c) = char::from_u32(secondary_cp + PRIMARY_OFFSET) {
            cx.icon_glowing(rect, &c.to_string(), primary, size, glow);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Glyph;

    /// **An icon made from a value that changes draws what it says now** — no placeholder glyph,
    /// and a change is drawn in place.
    #[test]
    fn an_icon_made_from_a_changing_glyph_follows_it() {
        use heca_reactive::{SignalGet as _, SignalUpdate as _, signal};
        let glyph = signal(Glyph::Folder);
        let icon = super::Icon::new(glyph);
        assert_eq!(
            icon.glyph.get_untracked(),
            Glyph::Folder,
            "starts at the value's own"
        );
        glyph.set(Glyph::Circle);
        assert_eq!(icon.glyph.get_untracked(), Glyph::Circle, "and follows it");
    }

    /// **An icon keeps its size in a row too narrow for everything** — the label beside it is what
    /// gives way, as an image keeps its size in CSS. The row sits in a wrapper, as a `View`'s does:
    /// that is where the row is held to its box, and where an icon that gave way was cut to a sliver.
    #[test]
    fn an_icon_in_a_squeezed_row_keeps_its_width() {
        use crate::builders::{Parent as _, PlaceExt as _};
        use crate::widgets::{Flex, Label};
        use crate::{LayoutEngine, Size, Visibility};
        let width = |room: f64| {
            let row = Flex::row()
                .child(super::Icon::new(Glyph::Folder).area("icon"))
                .child(Label::new("a label far too long for the row it sits in"));
            // In a wrapper, as a `View`'s row is: there the row is held to its box and squeezed.
            // Without one it overflows a column that has no set width, and nothing is squeezed.
            let mut root = Flex::column().child(Visibility::new().visible(true).child(row));
            LayoutEngine::new()
                .base_font(15.0)
                .compute(&mut root, Size::new(room, 40.0));
            crate::area(&root, "icon")
                .expect("the icon")
                .base()
                .bounds
                .size
                .w
        };
        assert_eq!(
            width(60.0),
            width(800.0),
            "squeezed, the icon keeps its width"
        );
    }

    /// `Glyph::ALL` must list **every** variant exactly once — it's the hand-kept list
    /// the compiler can't verify. Guard it by codepoint: each glyph's `secondary()` is
    /// unique, so a missing/duplicated entry shows up as a count or uniqueness failure.
    #[test]
    fn all_glyphs_have_unique_codepoints() {
        use std::collections::HashSet;
        let mut seen = HashSet::new();
        for &g in Glyph::ALL {
            let cp = g.secondary();
            assert!(
                seen.insert(cp),
                "duplicate secondary codepoint {cp:#06x} for {g:?}"
            );
        }
        assert_eq!(seen.len(), Glyph::ALL.len());
    }

    mod glow {
        use super::super::Icon;
        use crate::component::PaintCx;
        use crate::scene::{DrawCommand, Scene};
        use crate::theme::{GlowLevel, Theme};

        /// Paint one icon and report the halo on its **primary** glyph run (the last
        /// text command it emits).
        fn primary_glow(icon: Icon, glow_size: GlowLevel) -> Option<crate::scene::Glow> {
            let mut theme = Theme::default();
            theme.colors.glow_size = glow_size;
            let mut scene = Scene::new();
            {
                let mut cx = PaintCx::new(&mut scene, &theme);
                crate::component::paint_widget(&icon, &mut cx);
            }
            scene
                .iter()
                .filter_map(|cmd| match cmd {
                    DrawCommand::Text(t) => Some(t.glow),
                    _ => None,
                })
                .last()
                .expect("an icon paints at least one glyph run")
        }

        /// An icon is flat unless it asks for a halo — most icons sit inside a control
        /// that is already glowing, so haloing every one would double the light.
        #[test]
        fn an_icon_is_flat_by_default() {
            let glow = primary_glow(Icon::new(super::Glyph::Search), GlowLevel::Medium);
            assert!(glow.is_none(), "unglowing icon emitted {glow:?}");
        }

        /// Opting in puts the halo on the glyph run for the renderer to realize.
        #[test]
        fn opting_in_carries_a_halo_on_the_glyph_run() {
            let glow = primary_glow(
                Icon::new(super::Glyph::Search).glow(true),
                GlowLevel::Medium,
            );
            assert!(glow.is_some(), "glow(true) emitted no halo");
        }

        /// **The chokepoint.** A glyph halo is not a second glow system: it goes
        /// through the same `scaled_glow` as every surface, so the `glow_size` setting
        /// removes it along with the rest.
        #[test]
        fn glow_size_none_removes_the_glyph_halo() {
            let glow = primary_glow(Icon::new(super::Glyph::Search).glow(true), GlowLevel::None);
            assert!(glow.is_none(), "glow_size=none still emitted {glow:?}");
        }

        /// …and the level scales it, rather than the glyph baking a fixed intensity.
        #[test]
        fn glow_size_scales_the_glyph_halo() {
            let thin = primary_glow(Icon::new(super::Glyph::Search).glow(true), GlowLevel::Thin)
                .expect("thin halo");
            let large = primary_glow(Icon::new(super::Glyph::Search).glow(true), GlowLevel::Large)
                .expect("large halo");
            assert!(
                large.radius > thin.radius,
                "large halo radius {} should exceed thin's {}",
                large.radius,
                thin.radius
            );
        }
    }
}
