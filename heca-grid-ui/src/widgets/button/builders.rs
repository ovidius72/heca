//! The builder API: how a [`Button`] is constructed and configured — the
//! convenience constructors, the prop setters, and the accessors a container reads.

use super::*;
use crate::builders::PresenceExt as _;
use crate::color::Color;
use crate::component::Component;
use crate::component::{Edge, Outline};
use crate::style::{Align, Direction, Justify, Space};
use crate::widgets::{Icon, Label};
use heca_reactive::Signal;

#[heca_grid_ui_macros::props]
impl Button {
    /// A primary button with **no content** — compose it with [`child`](Parent::child) /
    /// [`icon`](Self::icon). A button that only says something is `Button::from("Save")`: the
    /// words fixed or following a value.
    pub fn new() -> Self {
        // A Tab stop with nothing wired to it yet, as a `<button>` is — and so one click target
        // (`is_one_click_target`): its press is its own before anything listens.
        let mut base = Base::new()
            .control(true)
            .radius(heca_theme::RadiusToken::CONTROL)
            .tab_stop(true);
        // One control = one Tab stop: focus never descends into composed content.
        base.focus_barrier = true;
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
            icon_only: heca_reactive::signal(false),
            has_icon: heca_reactive::signal(false),
            named_variant: false,
            label: crate::builders::LiveValue::fixed(String::new()),
            glyph: None,
        }
        // Content is laid out as a centered row; padding/gap derive from the size variant in
        // `remeasure`, and the variant itself is set via `LayoutExt::size`.
        .direction(Direction::Row)
        .align(Align::Center)
        .justify(Justify::Center)
        .declare_look()
        // The theme's padding and gap, read at the button's own size and font at every layout.
        .padding(Space::Theme(crate::measure!(widgets.button.base_padding)))
        .gap(Space::Theme(crate::measure!(widgets.button.gap)))
        .icon_only_look()
    }

    /// A leading [`Icon`] — sugar for a child, so `Button::from("Save").icon(Glyph::Check)` holds
    /// `[Icon, Label]`. The icon inherits the button's state color and size variant. **A property,
    /// not an append**: said again, it changes the glyph of the one icon the button has.
    #[heca_grid_ui_macros::prop]
    pub fn icon(mut self, glyph: Glyph) -> Self {
        match self.glyph {
            Some(shown) => heca_reactive::SignalUpdate::set(&shown, glyph),
            None => {
                // Leading, whatever was added before it: CSS `order: -1`, so the layout puts it
                // first.
                let shown = heca_reactive::signal(glyph);
                self.glyph = Some(shown);
                heca_reactive::SignalUpdate::set(&self.has_icon, true);
                self.base = self.base.child(Icon::new(glyph).glyph(shown).order(-1));
            }
        }
        self
    }

    /// Convenience constructors, one per variant — the words fixed or following a value, as
    /// [`from`](Self::from) takes them.
    pub fn primary(label: impl crate::builders::IntoLive<String>) -> Self {
        Self::from(label)
    }
    pub fn secondary(label: impl crate::builders::IntoLive<String>) -> Self {
        Self::from(label).variant(ButtonVariant::Secondary)
    }
    pub fn destructive(label: impl crate::builders::IntoLive<String>) -> Self {
        Self::from(label).variant(ButtonVariant::Destructive)
    }
    pub fn outline(label: impl crate::builders::IntoLive<String>) -> Self {
        Self::from(label).variant(ButtonVariant::Outline)
    }
    pub fn ghost(label: impl crate::builders::IntoLive<String>) -> Self {
        Self::from(label).variant(ButtonVariant::Ghost)
    }
    pub fn link(label: impl crate::builders::IntoLive<String>) -> Self {
        Self::from(label).variant(ButtonVariant::Link)
    }

    /// Mark the button as **held on** (toggled). When `true` it paints a persistent tone-tinted
    /// wash and a firm border under whatever its variant draws — the held version of a hover frame,
    /// matching the [`Toggle`](crate::widgets::Toggle) on-state — so it reads as an active *status*
    /// rather than a button that merely exists. Hover and press still layer on top, so an engaged
    /// button still brightens under the cursor.
    ///
    /// **The same state, and the same tokens, as
    /// [`IconButton::current`](crate::widgets::IconButton::current)** — a pane's zoom and float
    /// buttons look identical whether they are drawn as icons or as icons with words, which is what
    /// lets a [`ButtonGroup`](crate::widgets::ButtonGroup) hold them.
    #[heca_grid_ui_macros::prop]
    pub fn current(mut self, on: bool) -> Self {
        self.active = on;
        self
    }

    /// **Which variant this button is**, so a container can tell one that was left at the default
    /// from one that named its own — see
    /// [`ButtonGroup::variant`](crate::widgets::ButtonGroup::variant).
    pub fn variant_of(&self) -> ButtonVariant {
        self.variant
    }

    /// **The hue this button reads in**, overriding what its variant would use — its content, its
    /// hover wash and its held-on frame.
    ///
    /// The same builder [`IconButton::accent`](crate::widgets::IconButton::accent) has, and for the
    /// same reason: a button can be *about* something dangerous without being drawn as a boxed
    /// destructive control. In a row of quiet ghost buttons, a `Destructive` variant is the odd one
    /// out — it carries a border the others do not — where a ghost button in the danger hue reads
    /// as a cue.
    #[heca_grid_ui_macros::prop]
    pub fn accent(self, c: impl crate::builders::IntoLive<Color>) -> Self {
        crate::builders::ToneExt::accent(self, c)
    }

    /// **Show only the icon, keeping the words.** The label is not drawn and takes no space, and
    /// the button becomes square — the horizontal room a `Button` reserves exists for text, so a
    /// button with none is a button that is too wide by exactly that much.
    ///
    /// The words are still *carried*: they are what it says on hover, and what its row reads when a
    /// [`ButtonGroup`](crate::widgets::ButtonGroup) moves it into a menu. Nothing is lost by
    /// turning them off, which is what makes this the cheapest thing a group can give up.
    ///
    /// A button with no icon ignores it — hiding the words would leave an empty box.
    ///
    /// Fixed, or a value that changes — a group short of room hands its buttons one:
    /// `.icon_only(move || !words.get())`.
    #[heca_grid_ui_macros::prop]
    pub fn icon_only(self, on: impl crate::builders::IntoLive<bool>) -> Self {
        on.into_live().show_in(self.icon_only, &self.base);
        self
    }

    /// Set the variant, fixed or live. A button that names its own keeps it inside a group
    /// that has another — see [`group_variant`](Self::group_variant).
    #[heca_grid_ui_macros::prop]
    pub fn variant(mut self, variant: impl crate::builders::IntoLive<ButtonVariant>) -> Self {
        self.named_variant = true;
        crate::builders::live_option::bind_value(
            &mut self,
            crate::builders::live_option::Property::ButtonVariant,
            variant.into_live(),
            Self::take_variant,
        );
        self
    }

    /// **The variant of the group it is in, taken unless it named its own** — a value that may
    /// change, followed. A container styling a row as one control hands it to each of its buttons
    /// ([`ButtonGroup::variant`](crate::widgets::ButtonGroup::variant)).
    ///
    /// **A named variant is the whole look, frame included, and a group does not take it away.**
    /// A destructive button in a quiet row is the only framed one, and that is the style speaking:
    /// danger is boxed. Handing it the row's chrome and leaving it only the hue was tried and
    /// rejected — the variant is what the button looks like, not a colour a parent may restyle.
    #[heca_grid_ui_macros::host_only("a container's own value, handed to the buttons it holds")]
    pub fn group_variant(
        mut self,
        variant: impl crate::builders::IntoLive<Option<ButtonVariant>>,
    ) -> Self {
        let variant = variant.into_live();
        if let Some(now) = variant.now_untracked() {
            self.take_group_variant(now);
        }
        self.base.on_change(
            move || variant.now(),
            |button: &mut Self, variant| {
                if let Some(variant) = variant {
                    button.take_group_variant(variant);
                }
            },
        );
        self
    }

    /// Take `variant` from a group, unless it named its own.
    fn take_group_variant(&mut self, variant: ButtonVariant) {
        if !self.named_variant {
            self.take_variant(variant);
        }
    }

    /// Be `variant`, look included.
    fn take_variant(&mut self, variant: ButtonVariant) {
        self.variant = variant;
        self.wear_look();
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
        self.wear_look();
        self
    }

    /// **Put on the look the variant says** — the frame, the press flash and the focus ring's hue.
    /// Run when it is built and again whenever its variant changes, so the look cannot lag it.
    pub(super) fn wear_look(&mut self) {
        self.declare_content_ink();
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
        self.base.outline = outline;
        self.base.press_strength = strength;
        self.base.focus_ring_tone = ring;
    }
}

/// **A button that says `label`** — a bold [`Label`] in an empty button. The words are fixed
/// (`"Save"`) or follow a value (`move || title.get()`): the label shows them, and so do the
/// button's hover words. What the button says is read like any widget's, through
/// [`Component::text_summary`].
impl<T: crate::builders::IntoLive<String>> From<T> for Button {
    fn from(label: T) -> Self {
        let label = label.into_live();
        let empty = Self::new();
        let shows = empty.shows_icon_only();
        // The words stay in the tree, hidden while only the icon shows — CSS `display: none`: a
        // hidden child takes no room, and the words come back where they were.
        let mut b = empty.child(
            Label::new(label.clone())
                .font_weight(crate::style::FontWeight::Bold)
                .hidden(shows),
        );
        // **Its words, on hover, only while they are not on screen** — a button showing its icon
        // alone says what it does when the pointer rests on it; with its words back the tip says
        // nothing, and a tip that says nothing is not shown. A `.tooltip(..)` written by hand
        // replaces it.
        let words = label.clone();
        b.base.tooltip = Some(crate::widgets::tooltip::Tip::hidden_words(move || {
            if shows() { words.now() } else { String::new() }
        }));
        b.label = label;
        b
    }
}

impl Default for Button {
    fn default() -> Self {
        Self::new()
    }
}
