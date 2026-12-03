//! The builder API: how a [`Button`] is constructed and configured — the
//! convenience constructors, the prop setters, and the accessors a container reads.

use super::*;
use crate::color::Color;
use crate::component::Component;
use crate::component::{Edge, Outline};
use crate::style::{Align, Direction, Justify, Space};
use crate::widgets::{Icon, Label};
use heca_reactive::Signal;

#[heca_grid_ui_macros::props]
impl Button {
    /// An **empty** primary button — no content. Compose it with [`child`](Parent::child) /
    /// [`icon`](Self::icon).
    ///
    /// [`new`](Self::new) is the common case (a single label); this is the entry point when the
    /// content is a tree.
    pub fn empty() -> Self {
        // A Tab stop with nothing wired to it yet, as a `<button>` is — and so one click target
        // (`is_one_click_target`): its press is its own before anything listens.
        let mut base = Base::new()
            .radius(heca_theme::RadiusToken::CONTROL)
            .tab_stop(true);
        // One control = one Tab stop: focus never descends into composed content.
        base.focus_barrier = true;
        // Content is laid out as a centered row; padding/gap derive from the size variant in
        // `remeasure`, and the variant itself is set via `LayoutExt::size`.
        base.style.layout.direction = Direction::Row;
        base.style.layout.align = Align::Center;
        base.style.layout.justify = Justify::Center;
        // An even pace toward the lit state (`:hover:enabled`), from wherever it is.
        let hover = base.animate_flag(
            base.hover_lit(),
            crate::Transition::new(crate::Timing::theme(|theme| {
                theme.widgets.button.hover_duration
            }))
            .easing(crate::Easing::Linear),
        );
        Self {
            base,
            variant: ButtonVariant::Primary,
            show_glow: true,
            show_border: true,
            hover,
            active: false,
            icon_only: false,
            dangerous: false,
            label: String::new(),
            glyph: None,
        }
        .declare_look()
        // The theme's padding and gap, read at the button's own size and font at every layout.
        .padding(Space::Theme(crate::measure!(widgets.button.base_padding)))
        .padding_x(Self::padding_x_for(false))
        .gap(Space::Theme(crate::measure!(widgets.button.gap)))
    }

    /// A primary button showing `label` — sugar for [`empty`](Self::empty) plus a bold
    /// [`Label`] child.
    pub fn new(label: impl Into<String>) -> Self {
        let label = label.into();
        let mut b = Self::empty()
            .child(Label::new(label.clone()).font_weight(crate::style::FontWeight::Bold));
        b.label = label;
        b
    }

    /// Prepend a leading [`Icon`] — sugar for a child, so `Button::new("Save").icon(Glyph::Check)`
    /// holds `[Icon, Label]`. The icon inherits the button's state color and size variant.
    #[heca_grid_ui_macros::prop]
    pub fn icon(mut self, glyph: Glyph) -> Self {
        self.glyph = Some(glyph);
        self.base
            .children
            .insert(0, crate::WidgetModel::new(Icon::new(glyph)));
        self
    }

    /// **What this button's icon is**, or `None` when it has only words.
    ///
    /// Read by a container that has to render the button as something else — a
    /// [`ButtonGroup`](crate::widgets::ButtonGroup) building the menu row a collapsed button becomes. It
    /// asks rather than reaching into `children`, so the answer cannot depend on how the content
    /// happens to be composed.
    pub fn glyph(&self) -> Option<Glyph> {
        self.glyph
    }

    /// **The words this button carries.** Every constructor takes them, so a button always has
    /// some — which is what makes a [`ButtonGroup`](crate::widgets::ButtonGroup) collapse readable. Answered
    /// from its own field, so it is the same whether the words are being shown or not.
    pub fn label(&self) -> String {
        self.label.clone()
    }

    /// Append an already-boxed component — the seam for a subtree built by a mapper
    /// (`realize(&ViewNode)` returns `crate::WidgetModel`, which is not itself `Component` and so
    /// goes through the same builder). Mirrors [`Dialog::body`](crate::widgets::Dialog::body).
    #[heca_grid_ui_macros::host_only("composed content — a description uses `children`")]
    /// Convenience constructors, one per variant.
    pub fn primary(label: impl Into<String>) -> Self {
        Self::new(label)
    }
    pub fn secondary(label: impl Into<String>) -> Self {
        Self::new(label).variant(ButtonVariant::Secondary)
    }
    pub fn destructive(label: impl Into<String>) -> Self {
        Self::new(label).variant(ButtonVariant::Destructive)
    }
    pub fn outline(label: impl Into<String>) -> Self {
        Self::new(label).variant(ButtonVariant::Outline)
    }
    pub fn ghost(label: impl Into<String>) -> Self {
        Self::new(label).variant(ButtonVariant::Ghost)
    }
    pub fn link(label: impl Into<String>) -> Self {
        Self::new(label).variant(ButtonVariant::Link)
    }

    /// Mark the button as **held on** (toggled). When `true` it paints a persistent tone-tinted
    /// wash and a firm border under whatever its variant draws — the held version of a hover frame,
    /// matching the [`Toggle`](crate::widgets::Toggle) on-state — so it reads as an active *status* rather
    /// than a button that merely exists. Hover and press still layer on top, so an engaged button
    /// still brightens under the cursor.
    ///
    /// **The same state, and the same tokens, as [`IconButton::current`](crate::widgets::IconButton::current)**
    /// — a pane's zoom and float buttons look identical whether they are drawn as icons or as
    /// icons with words, which is what lets a [`ButtonGroup`](crate::widgets::ButtonGroup) hold them.
    #[heca_grid_ui_macros::prop]
    pub fn current(mut self, on: bool) -> Self {
        self.active = on;
        self
    }

    /// **Which variant this button is**, so a container can tell one that was left at the default
    /// from one that named its own — see [`ButtonGroup::variant`](crate::widgets::ButtonGroup::variant).
    pub fn variant_of(&self) -> ButtonVariant {
        self.variant
    }

    /// **The hue this button reads in**, overriding what its variant would use — its content, its
    /// hover wash and its held-on frame.
    ///
    /// The same builder [`IconButton::accent`](crate::widgets::IconButton::accent) has, and for the same
    /// reason: a button can be *about* something dangerous without being drawn as a boxed
    /// destructive control. In a row of quiet ghost buttons, a `Destructive` variant is the odd one
    /// out — it carries a border the others do not — where a ghost button in the danger hue reads
    /// as a cue.
    #[heca_grid_ui_macros::prop]
    pub fn accent(self, c: Color) -> Self {
        crate::builders::ToneExt::accent(self, c)
    }

    /// **Show only the icon, keeping the words.** The label is not drawn and takes no space, and
    /// the button becomes square — the horizontal room a `Button` reserves exists for text, so a
    /// button with none is a button that is too wide by exactly that much.
    ///
    /// The words are still *carried*: they are what it says on hover, and what its row reads when a
    /// [`ButtonGroup`](crate::widgets::ButtonGroup) moves it into a menu. Nothing is lost by turning them
    /// off, which is what makes this the cheapest thing a group can give up.
    ///
    /// A button with no icon ignores it — hiding the words would leave an empty box.
    #[heca_grid_ui_macros::prop]
    pub fn icon_only(mut self, on: bool) -> Self {
        Component::set_icon_only(&mut self, on);
        self
    }

    /// Set the variant.
    #[heca_grid_ui_macros::prop]
    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self.dangerous = variant == ButtonVariant::Destructive;
        self.declare_look()
    }

    /// **The font size** — a text step (`TextSize::Sm`), a theme measure, or pixels; see
    /// [`StyleExt::font_size`](crate::builders::StyleExt::font_size).
    #[heca_grid_ui_macros::prop]
    pub fn font_size(mut self, size: impl Into<crate::style::TextToken>) -> Self {
        crate::builders::set_font_size(&mut self, size);
        self.remeasure();
        self
    }

    /// Enable or disable the glow — both the hover glow and the faint theme
    /// rest glow (`interaction.control_rest_glow`). Default: enabled.
    #[heca_grid_ui_macros::prop]
    pub fn glow(mut self, enabled: bool) -> Self {
        self.show_glow = enabled;
        self
    }

    /// Show or hide the border (default: shown for bordered variants).
    #[heca_grid_ui_macros::prop]
    pub fn bordered(mut self, enabled: bool) -> Self {
        self.show_border = enabled;
        self.declare_look()
    }

    /// The hover-state signal.
    pub fn hovered(&self) -> Signal<bool> {
        self.base.pointer.hovered
    }
}

impl Button {
    /// **What its variant declares on its base**, the one place it is said: what it draws round its
    /// box — the held-on frame at the selection width, and, when it shows a border and is not a
    /// link, the theme's border; how strong its press flash is — stronger over a filled button so
    /// it reads over the fill, none for a link, whose text flashes instead; and the tone of its
    /// focus ring — a destructive button rings in its own danger, so the cue matches its border.
    fn declare_look(mut self) -> Self {
        let held = Outline::of(Edge::Selection);
        let outline = match self.show_border && self.variant != ButtonVariant::Link {
            true => held.or(Edge::Theme),
            false => held,
        };
        let strength: Option<crate::component::PressStrength> = match self.variant {
            ButtonVariant::Link => None,
            ButtonVariant::Primary | ButtonVariant::Destructive => {
                Some(|theme| theme.colors.widgets.button.filled_flash)
            }
            ButtonVariant::Secondary | ButtonVariant::Outline | ButtonVariant::Ghost => {
                Some(|theme| theme.colors.widgets.button.flash)
            }
        };
        let ring = (self.variant == ButtonVariant::Destructive).then_some(crate::Tone::Danger);
        self.base = self
            .base
            .outline(outline)
            .press_strength(strength)
            .focus_ring_tone(ring);
        self
    }
}
