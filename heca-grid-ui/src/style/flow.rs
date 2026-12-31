//! **How a container flows its children** — direction, justification, alignment and the semantic
//! size variant.

use super::*;

/// Main-axis direction of a flex container — CSS `flex-direction`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    #[default]
    Row,
    Column,
    /// A row laid out from the end — CSS `row-reverse`: visual only, so paint order, Tab order and
    /// the order letters are handed out stay the children's own (a label before its checkbox).
    RowReverse,
    /// A column laid out from the end — CSS `column-reverse`, visual only like `RowReverse`.
    ColumnReverse,
}

impl Direction {
    /// **Whether its main axis is horizontal** — a row either way round.
    pub fn is_row(self) -> bool {
        matches!(self, Self::Row | Self::RowReverse)
    }
}

/// Main-axis distribution of children.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Justify {
    #[default]
    Start,
    Center,
    End,
    SpaceBetween,
    SpaceAround,
    SpaceEvenly,
}

/// Cross-axis alignment of children.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Align {
    Start,
    Center,
    End,
    #[default]
    Stretch,
}

/// Overall **size variant** of a widget. Sets the widget's font **and** its
/// intrinsic padding / fixed dimensions together, so the whole control grows or
/// shrinks as one. The font is a text step of the theme, one per variant
/// (`widgets.control.text`), set centrally during layout (see
/// [`LayoutEngine`](crate::layout::LayoutEngine)); each widget reads one step per variant for its
/// own padding from the theme (`Base::sized`).
///
/// The default is `Normal`, a compact baseline. `Header` is the step *above* `Large` — an
/// emphasized control with a tight cluster padding, for icon buttons that sit in a pane/info-bar
/// header and must read a touch larger than the body text.
/// The steps named below are the default theme's.
/// Set per widget via [`LayoutExt::size`](crate::builders::LayoutExt::size).
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Default,
    Serialize,
    Deserialize,
    heca_grid_ui_macros::PropName,
)]
#[serde(rename_all = "snake_case")]
pub enum WidgetSize {
    /// **Supporting text** — a line of metadata under a name (text step `xs`), beside `Small`,
    /// which is for compact controls. A folder, a branch and its counts read as detail, not as a
    /// second title.
    Caption,
    /// Compact controls (text step `xs`).
    Small,
    /// The default — a step under the base font (text step `sm`).
    #[default]
    Normal,
    /// Roomy controls at the base font + padding (text step `base`).
    Large,
    /// Emphasized header controls (text step `xl`) in a tight cluster — for header /
    /// info-bar action buttons that should out-size the body text.
    Header,
}

impl WidgetSize {
    /// **The font this variant sets a control to**: its text step (`widgets.control.text`) at the
    /// theme's UI font — never a multiple of it.
    pub fn font(self, theme: &heca_theme::Theme) -> f32 {
        let text = self.pick(&theme.widgets.control.text);
        text.resolve_in(theme.root_font(), theme)
    }

    /// **This variant's measure** out of one per variant.
    pub fn pick<T: Copy>(self, by: &heca_theme::BySize<T>) -> T {
        match self {
            WidgetSize::Caption => by.caption,
            WidgetSize::Small => by.small,
            WidgetSize::Normal => by.normal,
            WidgetSize::Large => by.large,
            WidgetSize::Header => by.header,
        }
    }
}

impl Justify {
    pub(super) fn to_taffy(self) -> taffy::JustifyContent {
        use taffy::JustifyContent as J;
        match self {
            Justify::Start => J::START,
            Justify::Center => J::CENTER,
            Justify::End => J::END,
            Justify::SpaceBetween => J::SPACE_BETWEEN,
            Justify::SpaceAround => J::SPACE_AROUND,
            Justify::SpaceEvenly => J::SPACE_EVENLY,
        }
    }
}

impl Align {
    pub(super) fn to_taffy(self) -> taffy::AlignItems {
        use taffy::AlignItems as A;
        match self {
            Align::Start => A::START,
            Align::Center => A::CENTER,
            Align::End => A::END,
            Align::Stretch => A::STRETCH,
        }
    }
}

/// **What a widget does with what it holds past its own box** (CSS `overflow`).
///
/// - `Visible` (the default): nothing is cut; a child placed or grown past the edge shows there.
/// - `Clip` (CSS `overflow: clip`): what it holds is drawn, hit and picked only inside its box and
///   round corners, and its children size as usual — a chip whose segments shrink and are cut. It
///   is not a scroll container: as an item it keeps its content as its minimum.
/// - `Hidden` (CSS `overflow: hidden`): cut the same way, and a scroll container — its content
///   keeps its own size, it is moved by code and never by the user, and as an item of a flex line
///   it has no content minimum (a dot strip; a dialog's body that gives way in a short panel).
/// - `Scroll` (CSS `overflow: scroll`): a scroll container the user moves — a viewport, whose
///   content may be larger than it.
///
/// **Each axis has its own** (CSS `overflow-x` / `overflow-y`): `.overflow(..)` says both,
/// `.overflow_x(..)` and `.overflow_y(..)` one. An axis that does not cut is open — what hangs past
/// the box on it is drawn, hit and picked — so a strip cut at its ends keeps the glow and the focus
/// ring of what it holds above and below. (CSS would turn the open axis into `auto`; heca keeps it
/// open, which is what an author writing one axis means.)
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Default,
    Serialize,
    Deserialize,
    heca_grid_ui_macros::PropName,
)]
#[serde(rename_all = "snake_case")]
pub enum Overflow {
    #[default]
    Visible,
    Clip,
    Hidden,
    Scroll,
}

/// **How a widget lays out what it holds** — CSS `display`. A widget that says nothing has its own
/// default: a [`Flex`](crate::widgets::Flex) is `Flex`, a [`Grid`](crate::widgets::Grid) is `Grid`,
/// and a wrapper that only adds behaviour to what it holds (`FocusScope`, `KeyHint`,
/// `KeyHintGroup`, `Tooltip`, `Visibility`, `Elapsed`) is `Contents`. Out of the layout is
/// [`hidden`](crate::builders::PresenceExt::hidden), not a value here.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, heca_grid_ui_macros::PropName,
)]
#[serde(rename_all = "snake_case")]
pub enum Display {
    /// A flex container (CSS `display: flex`).
    Flex,
    /// A grid container (CSS `display: grid`).
    Grid,
    /// **No box of its own** (CSS `display: contents`): what it holds is laid out in its parent, as
    /// if written there. Its own size, edges, place, background and border are not used; its hint,
    /// tooltip and pointer area are the area its children cover.
    Contents,
}

impl Overflow {
    /// **Whether what the widget holds is cut to its box** — the one question paint, the pointer and
    /// the picker ask, so they cannot disagree about what is out of sight.
    pub fn cuts(self) -> bool {
        matches!(self, Self::Clip | Self::Hidden | Self::Scroll)
    }

    /// **Whether it is a scroll container** (CSS: `hidden` or `scroll`, never `clip`) — its
    /// content keeps its own size instead of giving way, and as an item of a flex line it has no
    /// content minimum.
    pub fn keeps_content_size(self) -> bool {
        matches!(self, Self::Hidden | Self::Scroll)
    }

    /// **Whether the user moves it** — the wheel, a drag of its thumb, the scroll keys. Only
    /// `Scroll`: a `Hidden` axis is moved by code alone, and shows no scrollbar.
    pub fn scrolled_by_user(self) -> bool {
        matches!(self, Self::Scroll)
    }
}
