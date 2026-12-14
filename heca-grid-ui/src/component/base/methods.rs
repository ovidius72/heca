//! What a [`Base`] answers and does.

use super::*;

/// The area a [`one_child`](Base::one_child) widget's own children are: itself.
const ONE_CHILD: &str = "";

impl Base {
    /// **How far its outlines reach past its box**, in whole logical pixels — what its
    /// [`outline`](crate::component::BaseFields::outline) draws outside the box (a selection edge,
    /// a ring), taking no layout space, like a CSS `outline`. The glow and the focus ring are not
    /// counted.
    pub fn outline_reach(&self, theme: &heca_theme::Theme) -> f32 {
        self.outline.reach(theme, self)
    }

    /// **The width of its own border**, in whole logical pixels — CSS `border`: drawn inside its
    /// box and part of it, so the layout lays what it holds out inside it
    /// ([`Outline::border`](crate::component::Outline::border)).
    pub fn border_width(&self, theme: &heca_theme::Theme) -> f32 {
        self.outline.border(theme, self)
    }

    /// **Draws `outline` round its box** — what a widget declares in its constructor.
    ///
    /// ```ignore
    /// let base = Base::new().outline(Outline::of(Edge::Theme));
    /// ```
    pub fn outline(mut self, outline: crate::component::Outline) -> Self {
        self.outline = outline;
        self
    }

    /// **A widget composing its own parts** — what its constructor holds, in order, through the
    /// same door as [`Parent::child`](crate::builders::Parent::child). For a widget that is not a
    /// container (an icon button, a checkbox, a tag): it says what it is made of, and its callers
    /// still cannot add children to it.
    ///
    /// ```ignore
    /// let base = Base::new()
    ///     .outline(Outline::of(Edge::Theme))
    ///     .radius(RadiusToken::CONTROL)
    ///     .child([WidgetModel::new(part), WidgetModel::new(label)]);
    /// ```
    pub fn child(mut self, parts: impl crate::builders::IntoChildren) -> Self {
        parts.attach(&mut self);
        self
    }

    /// **Where its callers' children go** — HTML `<slot>`: the part in area `name`, found at any
    /// depth among this widget's own parts. What its constructor says, once; every caller's
    /// [`child`](crate::builders::Parent::child) then lands there, and the widget writes no
    /// `child` of its own.
    ///
    /// ```ignore
    /// let base = Base::new()
    ///     .child([WidgetModel::new(header), WidgetModel::new(Flex::column().area(BODY))])
    ///     .content_area(BODY);
    /// ```
    pub fn content_area(self, area: &'static str) -> Self {
        self.slot_area(None, area, false)
    }

    /// **Its callers' children go here, before its own part in area `part`** — HTML's `<slot>`
    /// written before a part of the widget's own. The part stays after everything a caller adds, in
    /// the tree as on screen — so in Tab order and in the picker's letters too — however many
    /// children come after the widget was built: a toolbar's trailing ⋮.
    ///
    /// ```ignore
    /// let base = Base::new().child(WidgetModel::new(more.area(MORE))).content_before(MORE);
    /// ```
    pub fn content_before(mut self, part: &'static str) -> Self {
        self.content_areas
            .retain(|declared| declared.slot.is_some());
        self.content_areas.push(super::ContentArea {
            slot: None,
            area: part,
            single: false,
            before: true,
        });
        self
    }

    /// **Where the children a caller puts in slot `name` go** — HTML `<slot name="..">`: the part
    /// in area `area`. A caller fills it with
    /// [`child_in_slot`](crate::builders::Parent::child_in_slot); a widget's own builder for that
    /// slot (a dialog's `action`) goes through the same door.
    ///
    /// ```ignore
    /// let base = Base::new()
    ///     .child([WidgetModel::new(body), WidgetModel::new(Flex::row().area(ACTIONS))])
    ///     .content_area(BODY)
    ///     .named_content_area("actions", ACTIONS);
    /// ```
    pub fn named_content_area(self, name: &'static str, area: &'static str) -> Self {
        self.slot_area(Some(name), area, false)
    }

    /// **A named slot that holds one thing** — the part before a row's title, a frame's header
    /// actions: a caller's [`child_in_slot`](crate::builders::Parent::child_in_slot) **replaces**
    /// what it holds, so the last fill wins, children that followed a value included. The
    /// declaration says so once; no caller has to know.
    ///
    /// ```ignore
    /// // DockFrame's own declaration (dock_frame.rs): its header actions hold one thing.
    /// base.single_content_area(Self::ACTIONS, HEADER_ACTIONS_AREA)
    /// self.child_in_slot(Self::ACTIONS, menu)   // in place of what was there
    /// ```
    pub fn single_content_area(self, name: &'static str, area: &'static str) -> Self {
        self.slot_area(Some(name), area, true)
    }

    /// **Its children are one thing** — a layer's panel, a wrapper that shows and hides what it
    /// holds: a new child replaces the last, children that followed a value included, through the
    /// same door every child takes ([`fill_content`](Self::fill_content)). Said once, in the
    /// widget's constructor; no builder of its own clears or pushes.
    ///
    /// ```ignore
    /// let base = Base::new().one_child();
    /// self.base.fill_content(None, panel);   // in place of the last panel
    /// ```
    pub fn one_child(self) -> Self {
        self.slot_area(None, ONE_CHILD, true)
    }

    /// Slot `slot` is filled in the part in `area`; said again, the last declaration wins.
    fn slot_area(mut self, slot: Option<&'static str>, area: &'static str, single: bool) -> Self {
        self.content_areas.retain(|declared| declared.slot != slot);
        self.content_areas.push(super::ContentArea {
            slot,
            area,
            single,
            before: false,
        });
        self
    }

    /// **The base the children for `slot` are put in** — the part its content area names, or this
    /// one for the default slot of a widget that names none. A slot or a part that is not there is
    /// a defect, said loudly; the children then stay on this widget rather than vanish.
    fn content_mut(&mut self, slot: Option<&str>) -> &mut Base {
        let area = self
            .content_areas
            .iter()
            .find(|declared| declared.slot == slot)
            .map(|declared| declared.area);
        let Some(area) = area else {
            debug_assert!(slot.is_none(), "this widget has no slot named {slot:?}");
            return self;
        };
        if self
            .content_areas
            .iter()
            .any(|declared| declared.slot == slot && declared.before)
        {
            return self;
        }
        if area == ONE_CHILD {
            return self;
        }
        let Some(path) = self.nearest_area(area) else {
            debug_assert!(false, "content area {area:?} names no part of this widget");
            return self;
        };
        path.into_iter()
            .fold(self, |base, step| base.children[step].base_mut())
    }

    /// **Put `children` in slot `slot`** (`None` the default one), as the slot was declared: beside
    /// what it holds, or in place of it for a [single](Self::single_content_area) slot — what it
    /// held then goes, children that followed a value included. The one door of
    /// [`child`](crate::builders::Parent::child) and
    /// [`child_in_slot`](crate::builders::Parent::child_in_slot).
    pub fn fill_content(
        &mut self,
        slot: Option<&str>,
        children: impl crate::builders::IntoChildren,
    ) {
        let single = self
            .content_areas
            .iter()
            .any(|declared| declared.slot == slot && declared.single);
        let before = self
            .content_areas
            .iter()
            .find(|declared| declared.slot == slot && declared.before)
            .map(|declared| declared.area);
        let part = self.content_mut(slot);
        if single {
            part.children.clear();
            part.bound.clear();
        }
        match before.and_then(|area| {
            part.children
                .iter()
                .position(|c| c.base().grid_area.as_deref() == Some(area))
        }) {
            // Added where the slot is: the widget's own parts from there on move after them, and
            // so does every list that follows a value among them.
            Some(at) => {
                let own = part.children.split_off(at);
                let ranges = part.bound.len();
                children.attach(part);
                let added = part.children.len() - at;
                for range in &mut part.bound[..ranges] {
                    range.shift_after(at, added);
                }
                part.children.extend(own);
            }
            None => children.attach(part),
        }
    }

    /// **The way to the nearest part in area `name`**, level by level — the shallowest one wins, so
    /// a widget's own part is found before a part of the same name inside a widget it holds (a
    /// frame in another frame's header has a body too).
    fn nearest_area(&self, name: &str) -> Option<Vec<usize>> {
        let mut level: Vec<(Vec<usize>, &Base)> = vec![(Vec::new(), self)];
        while !level.is_empty() {
            let mut next = Vec::new();
            for (path, base) in level {
                for (step, child) in base.children.iter().enumerate() {
                    let mut way = path.clone();
                    way.push(step);
                    if child.base().grid_area.as_deref() == Some(name) {
                        return Some(way);
                    }
                    next.push((way, child.base()));
                }
            }
            level = next;
        }
        None
    }

    /// **The corner this widget declares** (CSS `border-radius`) — what its constructor says, the
    /// way [`outline`](crate::component::BaseFields::outline) says what it draws; a caller's
    /// [`StyleExt::radius`](crate::builders::StyleExt::radius) replaces it. Read back as pixels by
    /// [`corner`](Self::corner).
    ///
    /// ```ignore
    /// let base = Base::new().outline(Outline::of(Edge::Theme)).radius(RadiusToken::CONTROL);
    /// ```
    pub fn radius(mut self, radius: impl Into<heca_theme::RadiusToken>) -> Self {
        self.style.visual.radius = radius.into();
        self
    }

    /// **How strong its press flash is drawn** — a reading of the theme, so a reload re-weighs a
    /// widget already on screen; `None` draws no flash, for a widget that shows its press its own
    /// way ([`press_amount`](Self::press_amount)). Unset, a control flashes at the theme's
    /// `[widgets.control] flash`. The framework lights, fades and draws it.
    ///
    /// ```ignore
    /// let base = Base::new().press_strength(Some(|theme| theme.colors.widgets.toast.flash));
    /// ```
    pub fn press_strength(mut self, strength: Option<PressStrength>) -> Self {
        self.press_strength = strength;
        self
    }

    /// **Whether it is drawn dimmed while disabled** — the form controls' look, the browser's own
    /// `:disabled` style for a control. Off unless declared; the framework draws it over the widget
    /// and what it holds, with its corner.
    ///
    /// ```ignore
    /// let base = Base::new().radius(RadiusToken::CONTROL).dims_when_disabled(true);
    /// ```
    pub fn dims_when_disabled(mut self, dims: bool) -> Self {
        self.dims_when_disabled = dims;
        self
    }

    /// **One Tab stop for the whole control** — focus never descends into what it composes (a
    /// row's label and slots), declared once on the control's own base.
    ///
    /// ```ignore
    /// let base = Base::new().focus_barrier(true).child([leading, label, trailing]);
    /// ```
    pub fn focus_barrier(mut self, on: bool) -> Self {
        self.focus_barrier = on;
        self
    }

    /// **Whether the keyboard stops on it** — HTML `tabindex="0"`: Tab and a click give it the
    /// keyboard while it is enabled. A control that listens to a click is one already (the click
    /// door says so); a widget that takes the keyboard of its own — a text field, a tab strip, a
    /// terminal, a button with nothing wired to it yet, as a `<button>` is — declares it here.
    ///
    /// ```ignore
    /// let base = Base::new().tab_stop(true);
    /// ```
    pub fn tab_stop(mut self, stop: bool) -> Self {
        self.set_tab_stop(stop);
        self
    }

    /// The one writer of whether the keyboard stops on it: [`tab_stop`](Self::tab_stop), and the
    /// click door for a control that listens to a click.
    pub(crate) fn set_tab_stop(&mut self, stop: bool) {
        self.focusable = stop;
    }

    /// **Whether it is ringed while the keyboard has it** — CSS `:focus-visible`'s outline, on by
    /// default for every focusable widget. `false` is CSS `outline: none`, for a surface that shows
    /// where the keyboard is its own way (a dialog, a terminal, a grid with a cursor).
    ///
    /// ```ignore
    /// let base = Base::new().focus_ring(false);
    /// ```
    pub fn focus_ring(mut self, ring: bool) -> Self {
        self.focus_ring = ring;
        self
    }

    /// **It is a control** — a button, a row, a switch: one keyboard stop and one click target as
    /// soon as something listens to its click, with a control's hover and press layer. Declared
    /// once, in the control's constructor.
    ///
    /// ```ignore
    /// let base = Base::new().control(true);
    /// ```
    pub fn control(mut self, control: bool) -> Self {
        self.control = control;
        self
    }

    /// **Whether the control takes the press for its whole box** (`true` by default) — `false` for
    /// a control that holds controls of its own, so their press stays theirs.
    ///
    /// ```ignore
    /// let base = Base::new().control(true).whole_press(false);   // a card with its own buttons
    /// ```
    pub fn whole_press(mut self, whole: bool) -> Self {
        self.whole_press = whole;
        self
    }

    /// **Kept in view while `cursor` is true**, as well as while the keyboard has it — CSS
    /// `scrollIntoView` for the item a list's cursor is on, or the field a caret is in. The
    /// scrolling region around it follows.
    ///
    /// ```ignore
    /// let base = Base::new().reveal_while(nav);
    /// ```
    pub fn reveal_while(mut self, cursor: Signal<bool>) -> Self {
        self.reveal_while = Some(cursor);
        self
    }

    /// **Whether it asks to be kept in view now** — the keyboard on it, or its
    /// [`reveal_while`](Self::reveal_while) cursor, and its
    /// [`reveal_when`](crate::builders::FocusExt::reveal_when) allowing it. An open layer is never
    /// looked into for this: what a dialog holds is brought into view by its own scrolling.
    pub fn wants_visible(&self) -> bool {
        let cursor =
            self.focused_by_keyboard() || self.reveal_while.is_some_and(|on| on.get_untracked());
        let gate = self.reveal_gate.or(self.reveal_allowed);
        cursor && gate.is_none_or(|on| on.get_untracked())
    }

    /// Whether it declared itself a [`control`](Self::control).
    pub fn is_control(&self) -> bool {
        self.control
    }

    /// Whether, as a control, it takes the press for its whole box.
    pub fn takes_whole_press(&self) -> bool {
        self.control && self.whole_press
    }

    /// **The tone of its focus ring** — CSS `outline-color`: the tone shifted for contrast, so the
    /// ring matches what it surrounds (a destructive button rings in danger). `None` takes the
    /// theme's ring.
    ///
    /// ```ignore
    /// let base = Base::new().focus_ring_tone(Some(Tone::Danger));
    /// ```
    pub fn focus_ring_tone(mut self, tone: Option<crate::Tone>) -> Self {
        self.focus_ring_tone = tone;
        self
    }

    /// **How lit its press flash is now**, `0.0` to `1.0` — for a widget that shows its press its
    /// own way (a link's text, a chip's colours) and declares no flash of its own.
    pub fn press_amount(&self) -> f32 {
        self.press.amount()
    }

    /// A part owned by this container, without crossing into a nested component's template.
    pub(crate) fn child_in_area(&mut self, name: &str) -> Option<&mut crate::WidgetModel> {
        self.children
            .iter_mut()
            .find(|child| child.base().grid_area.as_deref() == Some(name))
    }

    /// **The child one step of a recorded path goes into** — for a walker that descends a path
    /// itself, one level at a time, doing something at each (delivering, bubbling). A part is
    /// found by its area or its key, never by this; [`node_at`](crate::node_at)
    /// follows a whole path.
    pub fn child_on_path(&self, step: usize) -> Option<&crate::WidgetModel> {
        self.children.get(step)
    }

    /// [`child_on_path`](Self::child_on_path), to change the child.
    pub fn child_on_path_mut(&mut self, step: usize) -> Option<&mut crate::WidgetModel> {
        self.children.get_mut(step)
    }

    /// **Seat `surface` above everything else this widget holds, under the name `key`** — how a
    /// window puts a dialog, a menu or a palette on screen. Re-seating under the same key replaces
    /// it.
    ///
    /// The seat is the holder's, written on the surface's **own box**: out of the flow at the
    /// holder's origin, both sizes left to the surface (a layer declares itself full-window, a
    /// context menu keeps its own size). Never through the surface's builders — on a `Dialog` those
    /// style its panel, and a seat written there put the panel in the window's corner.
    pub fn seat_surface(&mut self, key: &str, mut surface: crate::WidgetModel) {
        use crate::style::{Length, Placement};
        let base = surface.base_mut();
        // Answers the pointer the way a positioned wrapper does in a browser: through, except where
        // it covers something.
        base.surface = true;
        base.style.layout.placement = Some(Placement {
            left: Length::Percent(0.0),
            top: Length::Percent(0.0),
            width: Length::Auto,
            height: Length::Auto,
        });
        base.seat = Some(key.to_owned());
        let seated = self
            .children
            .iter_mut()
            .find(|child| child.base().seat.as_deref() == Some(key));
        match seated {
            Some(seated) => *seated = surface,
            None => crate::builders::IntoChildren::attach(surface, self),
        }
    }

    /// **The name a host seated this surface above the page under**, if it was seated — what the
    /// keyboard walks read to know a key is the surface's and not the page's behind it.
    pub fn surface_seat(&self) -> Option<&str> {
        self.seat.as_deref()
    }

    /// [`child_in_area`](Self::child_in_area) to read — for what only looks at a part, such as
    /// painting or hit-testing.
    pub(crate) fn child_area(&self, name: &str) -> Option<&crate::WidgetModel> {
        self.children
            .iter()
            .find(|child| child.base().grid_area.as_deref() == Some(name))
    }

    /// **Whether a use reaches it** — HTML's rule that a disabled element is not used: no click of
    /// any button, no run of them, no press from a key or a pick letter. The one place the rule is
    /// written; every door that uses a widget asks it.
    ///
    /// It is not "is there anything to press": that is
    /// [`activatable`](crate::component::BaseFields::activatable), asked
    /// beside it only where a press is made up (a key or a pick pressing a control). Kept apart on
    /// purpose — a control that listens only to a right or a triple click is never activatable, yet
    /// an enabled one is used.
    pub fn usable(&self) -> bool {
        !self.disabled.get_untracked()
    }

    /// **Does this widget declare anything the pointer could mean on it?** A handler, a focus
    /// stop, a drag or drop role, a cursor, a tooltip, a menu, a hint, or something painted (fill,
    /// border, glow). A box with none of these is layout only: where no child is, nothing is under
    /// the pointer but whatever is behind it.
    pub fn answers_pointer(&self) -> bool {
        let v = &self.style.visual;
        self.handlers.is_some()
            || self.focusable
            || self.draggable
            || self.drop_target
            || self.cursor.is_some()
            || self.tooltip.is_some()
            || self.context_menu.is_some()
            || self.hint.is_some()
            || v.fill.is_some()
            || v.border.is_some()
            || v.glow.is_some()
    }

    /// **The name this widget declares itself by** — its
    /// [`key`](crate::component::BaseFields::key), or its
    /// [`scope_key`](crate::component::BaseFields::scope_key) when it names a region rather than a
    /// row.
    ///
    /// The two fields stay separate for the reasons given on each: one says *which row*, the other
    /// *which region containing rows*, and only the first is a steppable cursor stop. But both are
    /// a name the widget chose about itself, so **everything that names a widget asks here** and
    /// they cannot disagree.
    ///
    /// This exists because they did disagree. [`nav::identity_of`](crate::nav::identity_of) read
    /// only `key`, so a dock — which declares itself with `scope_key` — contributed nothing to its
    /// children's names. Two docks holding the same rows produced two sets of identical identities,
    /// and anything keyed on identity silently addressed the wrong one: a remembered hint letter
    /// bounced between the two copies on every opening, and each dock's own name fell back to its
    /// decorative drag grip and shifted whenever a row was added.
    pub fn identity(&self) -> Option<&str> {
        self.key.as_deref().or(self.scope_key.as_deref())
    }

    /// **Does this widget answer to `name`?** Either declaration counts, so a container can be
    /// addressed by the region name it published without also inventing a row key.
    ///
    /// The lookup twin of [`identity`](Self::identity): that one asks what a widget is *called*,
    /// this one asks whether a given name reaches it. Both live here so no caller writes the
    /// `key`-or-`scope_key` test by hand and drifts from the other.
    pub fn answers_to(&self, name: &str) -> bool {
        self.key.as_deref() == Some(name) || self.scope_key.as_deref() == Some(name)
    }

    /// A base for a widget whose whole job is **arranging children** (a row, a grid, a wrapper):
    /// where none of its children is, the pointer goes to whatever is behind it, unless the widget
    /// declares something or paints (see [`answers_pointer`](Self::answers_pointer)). Every layout
    /// container starts here, so no author of one writes anything for it.
    pub fn container() -> Self {
        let mut base = Self::new();
        base.layout_only = true;
        base
    }

    /// A layer shares its containing viewport instead of taking space from sibling layers.
    /// Composed surfaces need the same outer box as the overlay they contain.
    pub(crate) fn viewport_layer() -> Self {
        let mut base = Self::new();
        base.style.layout.width = crate::Length::Percent(1.0);
        base.style.layout.height = crate::Length::Percent(1.0);
        base.style.layout.placement = Some(crate::style::Placement {
            left: crate::Length::Px(0.0),
            top: crate::Length::Px(0.0),
            width: crate::Length::Auto,
            height: crate::Length::Auto,
        });
        // On the window wherever it is written (`position: fixed`): a layer declared deep in a
        // page still covers the window and does not scroll with the page.
        base.style.layout.fixed = true;
        // A layer passes the pointer through where it covers nothing, wherever it is written —
        // the same rule a seated surface follows (`seat_surface`). Written in a page, a closed
        // dialog's window-sized box must not take the presses meant for the page under it.
        base.surface = true;
        // A layer over the window holds the keyboard for what it shows; a ring round the whole
        // window would mark nothing.
        base.focus_ring(false)
    }

    /// A new base with default style and an empty child list.
    pub fn new() -> Self {
        Self(Box::new(super::BaseFields {
            style: Style::default(),
            outline: crate::component::Outline::default(),
            flash: None,
            press: crate::effects::Flash::new(),
            press_strength: Some(super::control_press),
            dims_when_disabled: false,
            focus_ring: true,
            control: false,
            whole_press: true,
            reveal_while: None,
            reveal_allowed: None,
            reveal_gate: None,
            focus_ring_tone: None,
            grid_area: None,
            node: None,
            layout_tree: Cell::new(0),
            layout_cache: RefCell::new(None),
            bounds: Rectangle::from_size(Size::new(0.0, 0.0)),
            visible: signal(true),
            disabled: signal(false),
            focused: signal(false),
            focus_door: crate::focus::FocusDoor::default(),
            focus_visible: signal(false),
            focusable: false,
            focus_barrier: false,
            pointer_transparent: false,
            tab_index: None,
            children: Vec::new(),
            draggable: false,
            drag_gate: None,
            drag_kind: None,
            drag_chip: false,
            drag_by_handle: heca_reactive::signal(false),
            drag_handle: false,
            drop_target: false,
            accepts: Vec::new(),
            accepts_beside: Vec::new(),
            accepts_from: None,
            key: None,
            scope_key: None,
            keeps_keyboard: false,
            keyboard_to: None,
            focus_fallback: signal(false),
            font: 15.0,
            font_weight: crate::style::FontWeight::Regular,
            root_font: 15.0,
            input_style: heca_theme::InputStyle::default(),
            dialog_style: heca_theme::DialogStyle::default(),
            viewport: Size::new(f64::MAX, f64::MAX),
            layout_only: false,
            pointer: crate::pointer::PointerState::new(),
            handlers: None,
            props: None,
            built_from: None,
            cursor: None,
            context_menu: None,
            container_menu: false,
            container_actions: Vec::new(),
            active_descendant: None,
            surface: false,
            seat: None,
            content_areas: Vec::new(),
            hidden_while_empty: false,
            presence: crate::animation::Presence::new(),
            open: heca_reactive::signal(false),
            lock: false,
            captures_keyboard: None,
            hint: None,
            dispatch_handler: None,
            dispatch_to: None,
            hint_scopes: Vec::new(),
            picker_scope: None,
            tooltip: None,
            content_tone: None,
            on_close: None,
            on_close_wired: false,
            hintable: true,
            activatable: false,
            transparent: false,
            hint_label: heca_reactive::signal(None),
            hint_style: crate::widgets::HintStyle::default(),
            actions: Vec::new(),
            mounted: Cell::new(false),
            needs_paint: std::rc::Rc::new(Cell::new(true)),
            // A fresh widget is laid out by the pass that mounts it; it has nothing to re-request.
            needs_layout: std::rc::Rc::new(Cell::new(false)),
            watches: Vec::new(),
            followers: Default::default(),
            arrived: None,
            reactions: Vec::new(),
            scope: heca_reactive::Scope::new(),
            runs: Vec::new(),
            run_starts: Vec::new(),
            hover_lit: std::cell::OnceCell::new(),
            offset_box: Rectangle::new(Point::new(0.0, 0.0), Size::default()),
            content_size: Size::default(),
            offset_box_signal: std::cell::OnceCell::new(),
            scroll_size_signal: std::cell::OnceCell::new(),
            content_size_signal: std::cell::OnceCell::new(),
            open_due: None,
            bound: Vec::new(),
            hidden_value: None,
            weight_value: None,
            layout_values: Vec::new(),
            size_variant_value: None,
        }))
    }

    /// Whether the pointer is over this widget **or a descendant** — the CSS `:hover` rule.
    ///
    /// Read this instead of testing `bounds.contains(pos)`: the router already resolved which
    /// widget the pointer is over, including which one is on top and what is clipped away, and a
    /// private copy of the test cannot know either.
    pub fn hovered(&self) -> bool {
        self.pointer.is_hovered()
    }

    /// Mark this widget as needing a repaint and ask the host for a frame. Call on
    /// a visual change the host wouldn't otherwise know about — an animation step,
    /// a caret move, an imperative state edit. (Reactive state changes route here
    /// too, at their mutation site.)
    pub fn mark_needs_paint(&self) {
        self.dirty_next_paint();
        request_frame();
    }

    /// Retain damage for a frame already scheduled through `next_redraw`.
    pub(crate) fn dirty_next_paint(&self) {
        self.needs_paint.set(true);
    }

    /// Whether this widget needs repainting.
    pub fn needs_paint(&self) -> bool {
        // A tooltip's bubble appearing, moving or going is a repaint nobody marked: it happens on a
        // timed wake (`widgets::tooltip::bubble_changed`).
        self.needs_paint.get() || crate::widgets::tooltip::bubble_changed(self)
    }

    /// Clear the repaint flag — the renderer calls this once the widget is painted.
    pub fn clear_needs_paint(&self) {
        self.needs_paint.set(false);
    }

    /// **Show or hide this widget — the one way to do it.**
    ///
    /// `hidden` is the engine's `display: none`: the widget leaves the layout entirely, and
    /// everything after it moves. So flipping it is a **layout** change, not a paint one, and this
    /// asks for the pass that re-places the siblings — which is why nothing should ever write
    /// `style.layout.hidden` directly. Writing it by hand is how a dock's rows ended up painted on
    /// top of each other and a sidebar row stayed collapsed with its content already arrived: the
    /// value was right and nobody had moved anything.
    ///
    /// **It only asks when the value actually changes.** That is what makes it safe to call from
    /// `remeasure`, which runs *inside* the layout pass: re-applying the same state there marks
    /// nothing, so a widget that syncs itself every pass cannot request one every pass.
    /// **Bring `hidden` in line with the value it follows**, if it was given a changing one
    /// ([`hidden`](crate::builders::PresenceExt::hidden)). Run by the layout pass on every node, so
    /// the frame in which the value changed also lays the widget in or out.
    pub(crate) fn apply_hidden_value(&mut self) {
        let authored = self.hidden_value.as_ref().map(|hidden| hidden.now());
        // `:empty` is asked after the children that follow a value are in step, so a list that
        // just emptied takes its holder out on the same pass.
        if self.hidden_while_empty {
            self.set_hidden(authored.unwrap_or(false) || self.holds_nothing());
        } else if let Some(hidden) = authored {
            self.set_hidden(hidden);
        }
    }

    /// **Declare the weight of its text** — fixed or followed; the layout pass resolves it and
    /// hands it to every text inside that declares none (CSS `font-weight`). A change lays it out
    /// again, because bold text is wider.
    pub(crate) fn declare_font_weight(
        &mut self,
        weight: crate::builders::LiveValue<crate::style::FontWeight>,
    ) {
        if weight.changes() {
            let watched = weight.clone();
            self.relayout_on(move || {
                watched.now();
            });
        }
        self.weight_value = Some(weight);
    }

    /// **Whether it holds nothing to show**: no children, or only parts that are themselves
    /// empty while empty — a row whose one part is a slot nobody filled is as empty as a row with
    /// no part at all. Read off the tree as it stands, so it is right on the pass that asks.
    fn holds_nothing(&self) -> bool {
        self.children.iter().all(|child| {
            let part = child.base();
            part.hidden_while_empty && part.holds_nothing()
        })
    }

    /// **Out of the layout while it holds no children** — what
    /// [`hidden_while_empty`](crate::builders::PresenceExt::hidden_while_empty) says, for a node
    /// already built and boxed (a description's prop).
    pub fn set_hidden_while_empty(&mut self, on: bool) {
        self.hidden_while_empty = on;
        self.mark_needs_layout();
    }

    pub fn set_hidden(&mut self, hidden: bool) {
        if self.style.layout.hidden != hidden {
            self.style.layout.hidden = hidden;
            // **Coming back, it has no box yet.** A hidden widget is `display: none`, so the layout
            // gives it a zero rect at the origin; revealing it does not undo that, and the bounds
            // it still carries say it is a nothing in the window's top-left corner. Most of a
            // widget draws from those bounds and so draws nothing — but an icon is a glyph at the
            // font's size, drawn wherever its box says it is, so a revealed button put its icon in
            // the corner of the screen for the frame before the next layout reached it. During a
            // drag that is continuous, and it is red when the button is a destructive one.
            //
            // Clearing the layout node says the truth — nothing has placed this yet — and
            // [`paint_child`](crate::paint_child) already declines to draw what has never been
            // placed. The layout this same call asks for supplies the box, and it draws from then
            // on. One rule, rather than every widget learning to distrust its own bounds.
            if !hidden {
                self.node = None;
            }
            self.mark_needs_layout();
        }
    }

    /// **Declare it in or out of the layout while it is being built** — the
    /// [`hidden`](crate::builders::PresenceExt::hidden) builder. Building asks for nothing: the
    /// widget is laid out with its tree, so a widget that was never placed asks for no frame. One
    /// already placed is changed as [`set_hidden`](Self::set_hidden) changes it.
    pub(crate) fn declare_hidden(&mut self, hidden: bool) {
        if self.node.is_some() {
            self.set_hidden(hidden);
        } else if self.style.layout.hidden != hidden {
            self.style.layout.hidden = hidden;
            self.needs_layout.set(true);
        }
    }

    /// Whether this widget is out of the layout entirely (`display: none`).
    pub fn is_hidden(&self) -> bool {
        self.style.layout.hidden
    }

    /// **Say that this widget's tree changed and must be laid out again.**
    ///
    /// Call it when you add or remove children outside the layout pass — reconciling a host-owned
    /// list, revealing a subtree, growing a row. A repaint is not enough: the widget's siblings are
    /// still laid out around the shape the tree used to have.
    ///
    /// It also requests a frame, so a host that is otherwise idle wakes up to run the pass.
    ///
    /// **Why this exists.** A stacked notification removes its card only once the card's exit has
    /// played — several frames after the click that dismissed it. Nothing re-laid-out at that
    /// moment, so the cards below it kept their old positions until some unrelated click happened
    /// to trigger a layout, and the gap where the card had been simply sat there
    pub fn mark_needs_layout(&self) {
        self.needs_layout.set(true);
        request_frame();
    }

    /// **This widget shows what `read` reads: when any of it changes, the widget is measured and
    /// drawn again** — and the host is asked for the frame. What a widget's size depends on (a
    /// label's text) is declared once, where the value is handed over; nothing checks it every
    /// frame.
    ///
    /// The browser's shape: changing an element's text re-lays it out with nothing else written;
    /// Flutter's `markNeedsLayout` from a render object's setter; SwiftUI re-running a view's
    /// `body` when an `@Observable` value it read changes.
    ///
    /// Library-internal: a widget author never calls it — the live-value builders do
    /// ([`LiveValue::layout_in`](crate::builders::LiveValue)), so a value handed over is followed
    /// with nothing written by hand.
    pub(crate) fn relayout_on(&mut self, read: impl Watched) {
        self.watches.push(Watch {
            read: read.into_read(),
            relayout: true,
            key: None,
        });
    }

    /// [`relayout_on`](Self::relayout_on), **for `key`**: said again for the same key — a size
    /// builder called twice — it replaces what that key followed rather than adding to it.
    pub(crate) fn relayout_on_as<K: PartialEq + 'static>(&mut self, key: K, read: impl Watched) {
        self.unfollow(&key);
        self.watches.push(Watch {
            read: read.into_read(),
            relayout: true,
            key: Some(Box::new(key)),
        });
    }

    /// **Run `make` as what this widget follows for `key`** — its effects live until the widget is
    /// dropped or a later call for the same key replaces them. The one door a builder that may be
    /// called again sets up a follower through.
    pub(crate) fn follow_as<K: PartialEq + 'static, R: 'static>(
        &self,
        key: K,
        make: impl FnOnce() -> R,
    ) -> R {
        self.followers.replace(self.scope, Box::new(key), make)
    }

    /// **Stop what this widget follows for `key`** — what has started. See
    /// [`unfollow`](Self::unfollow) for one not started yet as well.
    pub(crate) fn stop_following<K: PartialEq + 'static>(&self, key: &K) {
        self.followers.drop_key(key);
    }

    /// **Stop what this widget follows for `key`**, started or not.
    pub(crate) fn unfollow<K: PartialEq + 'static>(&mut self, key: &K) {
        self.stop_following(key);
        self.watches
            .retain(|watch| !watch.key.as_ref().is_some_and(|held| held.same(key)));
    }

    /// **This widget shows what `read` reads: when any of it changes, the widget is drawn again**,
    /// with no new layout — for a value that changes how it looks, never its size (a glyph in a
    /// box of fixed size, a colour). See [`relayout_on`](Self::relayout_on).
    pub(crate) fn repaint_on(&mut self, read: impl Watched) {
        self.watches.push(Watch {
            read: read.into_read(),
            relayout: false,
            key: None,
        });
    }

    /// **A frame requester for background work whose result this widget shows** (an image being
    /// decoded): when the work calls it, the widget is laid out again on the next frame. Nothing
    /// checks the work every frame — the work says when it is done.
    pub(crate) fn layout_wake(&mut self) -> crate::component::FrameWake {
        let arrived = self.arrived.get_or_insert_with(Default::default).clone();
        crate::frame_waker().marking(arrived)
    }

    /// **After `read` gives a new value, run `act` on this widget with it** — once, in the next
    /// frame, never otherwise. The mechanism behind the public `on_change(value, ..)`: SwiftUI
    /// `.onChange(of:perform:)`, React `useEffect(fn, [deps])`. `W` is the widget whose base this
    /// is; `act` receives it back.
    ///
    /// For an action — something the widget does because the value changed (bring the selected row
    /// into view, hand out letters as a picker opens). A value the widget only *shows* is followed
    /// with [`relayout_on`](Self::relayout_on) / [`repaint_on`](Self::repaint_on) instead.
    pub(crate) fn on_change<W: 'static, T: Clone + PartialEq + 'static>(
        &mut self,
        read: impl Fn() -> T + 'static,
        act: impl Fn(&mut W, T) + 'static,
    ) {
        let reaction =
            heca_reactive::with_scope(self.scope, || crate::component::Reaction::new(read, act));
        self.reactions.push(reaction);
    }

    /// **Start following what this widget declared it shows** — run by the layout pass the first
    /// time it measures the widget. Not earlier: the values written while a tree is being built
    /// (a button writing its label's text) are not changes, and a widget being built is measured
    /// anyway, so following them then would only ask for frames nobody needs. The sources of the
    /// values it moves are followed from the same moment, for the same reason.
    pub(crate) fn start_watching(&mut self) {
        let scope = self.scope;
        if self.open_due.is_none() {
            // **Its open flag drives its arrival and exit**, whoever writes it: the frame walk
            // shows or closes the widget when the flag and its presence disagree. The first value
            // counts too, so a flag raised before the first layout is not lost.
            let (open, due) = (self.open, std::rc::Rc::new(std::cell::Cell::new(None)));
            let said = due.clone();
            heca_reactive::with_scope(scope, || {
                crate::component::keep_due(said, move || heca_reactive::SignalGet::get(&open));
            });
            self.open_due = Some(due);
        }
        for start in self.run_starts.drain(..) {
            heca_reactive::with_scope(scope, start);
        }
        for Watch {
            read,
            relayout,
            key,
        } in std::mem::take(&mut self.watches)
        {
            let (layout, paint) = (self.needs_layout.clone(), self.needs_paint.clone());
            let watch = move || {
                heca_reactive::create_effect(move |seen: Option<()>| {
                    read();
                    // The first run only learns what it reads.
                    if seen.is_some() {
                        if relayout {
                            layout.set(true);
                        }
                        paint.set(true);
                        request_frame();
                    }
                })
            };
            match key {
                Some(key) => self.followers.replace(scope, key, watch),
                None => heca_reactive::with_scope(scope, watch),
            }
        }
    }

    /// **A value moving to each new value of `source`** — CSS `transition`, SwiftUI `.animation(_,
    /// value:)`. Read the handle where the widget draws; the widget is drawn again on every frame
    /// the value moves, and nothing steps it by hand:
    ///
    /// ```ignore
    /// // a toggle's knob, in its constructor:
    /// let knob = base.animate(move || if on.get() { 1.0 } else { 0.0 }, Transition::new(Speed::Fast));
    /// ```
    ///
    /// It starts at the source's value. A new value runs for the full time from where it is; going
    /// back to where it came from takes only the share of the way it undoes; the same value
    /// changes nothing; no time at all is a cut. While the widget is not shown nothing moves and no
    /// frame is asked for: shown again, it is at its source's value.
    pub fn animate<T: crate::animation::Interpolate>(
        &mut self,
        source: impl crate::builders::IntoLive<T>,
        how: crate::animation::Transition,
    ) -> crate::animation::Animated<T> {
        use crate::animation::run::{Moving, TransitionRun, follow_source};
        let source = source.into_live();
        let out = heca_reactive::signal(source.now_untracked());
        self.repaint_on(out);
        if source.changes() {
            let state = std::rc::Rc::new(std::cell::RefCell::new(Moving::new(out, how)));
            let follows = std::rc::Rc::downgrade(&state);
            self.run_starts
                .push(Box::new(move || follow_source(follows, source)));
            self.runs.push(Box::new(TransitionRun(state)));
        }
        crate::animation::Animated {
            value: out.read_only(),
        }
    }

    /// **A value settling toward `source`** — the motion of a view following a target that keeps
    /// moving (a cursor, a streaming log). Each frame covers the same share of what is left to the
    /// source as it is now, so a source that moves every few milliseconds is followed with no stop
    /// at each move; see [`Glide`](crate::animation::Glide). Like [`animate`](Self::animate): it
    /// moves only while shown, asks for frames only while it moves, and stops with the widget.
    ///
    /// ```ignore
    /// let shift = base.glide(target, Glide::new(Speed::Fast));
    /// shift.snap(); // a wheel notch: there now
    /// ```
    pub fn glide<T: crate::animation::Distance>(
        &mut self,
        source: impl crate::builders::IntoLive<T>,
        how: crate::animation::Glide,
    ) -> crate::animation::Gliding<T> {
        use crate::animation::run::{GlideRun, Settling, follow_glide};
        let source = source.into_live();
        let out = heca_reactive::signal(source.now_untracked());
        let snaps = heca_reactive::signal(());
        self.repaint_on(out);
        if source.changes() {
            let state = std::rc::Rc::new(std::cell::RefCell::new(Settling::new(out, how)));
            let follows = std::rc::Rc::downgrade(&state);
            self.run_starts
                .push(Box::new(move || follow_glide(follows, source, snaps)));
            self.runs.push(Box::new(GlideRun(state)));
        }
        crate::animation::Gliding {
            value: out.read_only(),
            snaps,
        }
    }

    /// What the open flag said since the last frame, taken so it is acted on once.
    pub(crate) fn take_open_due(&self) -> Option<bool> {
        self.open_due.as_ref().and_then(|due| due.take())
    }

    /// **An amount following a yes-or-no** — `0.0` while `flag` is false, `1.0` while it is true,
    /// moving between them as [`animate`](Self::animate) moves any value. What a switch's knob, a
    /// check mark or a hover glow reads where it draws:
    ///
    /// ```ignore
    /// let lit = base.animate_flag(base.hover_lit(), Transition::new(Speed::Fast));
    /// ```
    pub fn animate_flag(
        &mut self,
        flag: impl crate::builders::IntoLive<bool>,
        how: crate::animation::Transition,
    ) -> crate::animation::Animated<f32> {
        let amount = flag.into_live().map(|on| if on { 1.0 } else { 0.0 });
        self.animate(amount, how)
    }

    /// **Where this element's text colour is held**
    /// ([`content_tone`](crate::builders::ToneExt::content_tone)) —
    /// made in the widget's scope the first time it is set, and drawing the widget again whenever
    /// it changes.
    pub(crate) fn content_tone_target(&mut self) -> Signal<Option<crate::Tone>> {
        if let Some(held) = self.content_tone {
            return held;
        }
        let held = heca_reactive::with_scope(self.scope, || heca_reactive::signal(None));
        self.repaint_on(held);
        self.content_tone = Some(held);
        held
    }

    /// **Hovered and enabled** — CSS `:hover:enabled`, the state a control lights in. One value per
    /// widget, made the first time it is asked for and followed wherever it is read.
    pub fn hover_lit(&self) -> heca_reactive::Memo<bool> {
        *self.hover_lit.get_or_init(|| {
            let (hovered, disabled) = (self.pointer.hovered, self.disabled);
            heca_reactive::with_scope(self.scope, || {
                heca_reactive::create_memo(move |_| hovered.get() && !disabled.get())
            })
        })
    }

    /// **Its box, relative to its parent's box, before scroll and placement shifts** — CSS's
    /// `offsetLeft` / `offsetTop` / `offsetWidth` / `offsetHeight`, read now. The layout pass
    /// writes it before this widget's `on_layout`, so it is current there, in paint and in an
    /// event; scrolling or an arrival moves what is painted, never this.
    ///
    /// **Which to use where:** read in `on_layout`, paint or an event — `offset_box()`; follow from
    /// a builder or a memo — [`offset_box_signal`](Self::offset_box_signal).
    ///
    /// ```ignore
    /// fn on_layout(&mut self) {
    ///     let header = self.header.base().offset_box();
    ///     self.body_top = header.loc.y + header.size.h;
    /// }
    /// ```
    pub fn offset_box(&self) -> Rectangle {
        self.offset_box
    }

    /// **How far its content reaches, from its top-left** — CSS's `scrollWidth` / `scrollHeight`,
    /// read now: the farthest edge of the children it lays out, never less than its own size. A
    /// placed child (out of the flow) and a hidden one are not part of it. Written by the layout
    /// pass with `offset_box`, and like it, before scroll shifts.
    ///
    /// **Which to use where:** read in `on_layout`, paint or an event — `scroll_size()`; follow
    /// from a builder or a memo — [`scroll_size_signal`](Self::scroll_size_signal).
    ///
    /// ```ignore
    /// fn on_layout(&mut self) {
    ///     let bottom = self.base().scroll_size().h - self.base().bounds.size.h;
    /// }
    /// ```
    pub fn scroll_size(&self) -> Size {
        self.content_size.at_least(self.offset_box.size)
    }

    /// **How far its content reaches, from its top-left, NOT floored at its own size** — what
    /// centring reads: content smaller than the box shows here as smaller, where
    /// [`scroll_size`](Self::scroll_size) reports the box. The same children count: the ones it
    /// lays out, not a placed or a hidden one. Written by the layout pass with
    /// `offset_box`, before scroll shifts.
    ///
    /// **Which to use where:** read in `on_layout`, paint or an event — `content_size()`; follow
    /// from a builder or a memo — [`content_size_signal`](Self::content_size_signal).
    ///
    /// ```ignore
    /// fn on_layout(&mut self) {
    ///     let slack = self.base().bounds.size.h - self.base().content_size().h;
    /// }
    /// ```
    pub fn content_size(&self) -> Size {
        self.content_size
    }

    /// **`offset_box` as a value to follow** — what a builder or a memo reads.
    /// The layout pass publishes it once per pass, only when it changed, and all together, so a
    /// follower runs after every box in the tree is final and sees no box new beside one old; a
    /// scroll wakes nobody.
    ///
    /// **Which to use where:** follow from a builder or a memo — `offset_box_signal()`; read in
    /// `on_layout`, paint or an event — `offset_box`.
    ///
    /// Asked for before it was published, it asks for one more layout pass, which publishes it.
    ///
    /// ```ignore
    /// // an underline that follows the selected tab, read from the tab itself
    /// let tab = selected_tab.base().offset_box_signal();
    /// underline.left(move || tab.get().loc.x).width(move || tab.get().size.w)
    /// ```
    pub fn offset_box_signal(&self) -> heca_reactive::ReadSignal<Rectangle> {
        self.offset_box_signal
            .get_or_init(|| self.published(self.offset_box))
            .read_only()
    }

    /// **[`scroll_size`](Self::scroll_size) as a value to follow** — published with
    /// [`offset_box_signal`](Self::offset_box_signal), in the same batch.
    ///
    /// **Which to use where:** follow from a builder or a memo — `scroll_size_signal()`; read in
    /// `on_layout`, paint or an event — [`scroll_size`](Self::scroll_size).
    ///
    /// ```ignore
    /// let reach = region.base().scroll_size_signal();
    /// let can_scroll = move || reach.get().h > region_height.get();
    /// ```
    pub fn scroll_size_signal(&self) -> heca_reactive::ReadSignal<Size> {
        self.scroll_size_signal
            .get_or_init(|| self.published(self.scroll_size()))
            .read_only()
    }

    /// **`content_size` as a value to follow** — published with
    /// [`offset_box_signal`](Self::offset_box_signal), in the same batch.
    ///
    /// **Which to use where:** follow from a builder or a memo — `content_size_signal()`; read in
    /// `on_layout`, paint or an event — `content_size`.
    ///
    /// ```ignore
    /// let content = region.base().content_size_signal();
    /// let fits = move || content.get().h <= region_height.get();
    /// ```
    pub fn content_size_signal(&self) -> heca_reactive::ReadSignal<Size> {
        self.content_size_signal
            .get_or_init(|| self.published(self.content_size))
            .read_only()
    }

    /// A value the layout pass will publish, made in this widget's scope — and one more pass
    /// asked for, so it is published before anything is drawn from it.
    fn published<T: 'static>(&self, before: T) -> heca_reactive::Signal<T> {
        self.mark_needs_layout();
        heca_reactive::with_scope(self.scope, || heca_reactive::signal(before))
    }

    /// The published box, if anything asked for it — the layout pass's half.
    pub(crate) fn published_box(&self) -> Option<heca_reactive::Signal<Rectangle>> {
        self.offset_box_signal.get().copied()
    }

    /// The published content reach, if anything asked for it — the layout pass's half.
    pub(crate) fn published_scroll_size(&self) -> Option<heca_reactive::Signal<Size>> {
        self.scroll_size_signal.get().copied()
    }

    /// The published content size, if anything asked for it — the layout pass's half.
    pub(crate) fn published_content_size(&self) -> Option<heca_reactive::Signal<Size>> {
        self.content_size_signal.get().copied()
    }

    /// **A value worked out again at the moment it says it changes** — the library's `Timer`: a
    /// clock's words, a "3m ago" that turns into "4m ago". `read` gives the value now and how long
    /// until it next changes (`None`: never again); the library works it out again then, and the
    /// host sleeps until that moment — no frame in between, none at all while the widget is not
    /// shown. **What `read` reads is followed**: a deadline it reads from a signal, said or moved
    /// after the timer was made, is worked out again at the next frame, so it is never missed.
    ///
    /// ```ignore
    /// let words = base.timer(move || (ago(at), until_next_change(at)));
    /// // in the widget's tree:
    /// Label::new(move || words.get())
    /// ```
    pub fn timer<T: Clone + PartialEq + 'static>(
        &mut self,
        read: impl Fn() -> (T, Option<std::time::Duration>) + 'static,
    ) -> crate::animation::Timer<T> {
        use crate::animation::run::{Ticking, TimerRun};
        let (first, _) = read();
        let out = heca_reactive::signal(first);
        // Made in the widget's scope: what it follows is let go with the widget.
        let ticking = heca_reactive::with_scope(self.scope, || Ticking::new(out, read));
        self.runs
            .push(Box::new(TimerRun(std::cell::RefCell::new(ticking))));
        crate::animation::Timer {
            value: out.read_only(),
        }
    }

    /// **A value moving from `from` to `to` on its own** — CSS `animation`. It plays from the
    /// moment it is made, once unless the cycle repeats, and rests at `to`; read the handle where
    /// the widget draws:
    ///
    /// ```ignore
    /// let sweep = base.cycle(0.0, 1.0, Cycle::new(period).easing(Easing::Linear).repeat_forever());
    /// ```
    ///
    /// [`Cycling::running`](crate::animation::Cycling::running) plays and stops it,
    /// [`Cycling::restart`](crate::animation::Cycling::restart) starts it over. While the widget is
    /// not shown it does not move and asks for no frame; shown again, it starts from `from`.
    pub fn cycle<T: crate::animation::Interpolate>(
        &mut self,
        from: T,
        to: T,
        how: crate::animation::Cycle,
    ) -> crate::animation::Cycling<T> {
        use crate::animation::run::{CycleRun, FirstRun, Looping, follow_control};
        use heca_reactive::SignalGet as _;
        let out = heca_reactive::signal(from.clone());
        self.repaint_on(out);
        let state = std::rc::Rc::new(std::cell::RefCell::new(Looping::new(out, from, to, how)));
        let playing = heca_reactive::signal(true);
        let paused = heca_reactive::signal(false);
        let restarts = heca_reactive::signal(());
        let (plays, holds, restarted) = (
            std::rc::Rc::downgrade(&state),
            std::rc::Rc::downgrade(&state),
            std::rc::Rc::downgrade(&state),
        );
        // Followed from the first layout, as everything a widget shows: whether it plays is applied
        // then, so a cycle told not to run never starts.
        self.run_starts.push(Box::new(move || {
            follow_control(
                plays,
                move || playing.get(),
                FirstRun::Applies,
                |looping, on| Some(looping.play(on)),
            );
            follow_control(
                holds,
                move || paused.get(),
                FirstRun::Applies,
                |looping, held| looping.hold(held),
            );
            follow_control(
                restarted,
                move || restarts.get(),
                FirstRun::Learns,
                |looping, ()| looping.restart(),
            );
        }));
        self.runs.push(Box::new(CycleRun(state)));
        crate::animation::Cycling {
            value: out.read_only(),
            playing,
            paused,
            restarts,
            running_follower: crate::component::followers::FollowerSlot::new(self.scope),
            paused_follower: crate::component::followers::FollowerSlot::new(self.scope),
        }
    }

    /// **Step the values it moves by `dt` seconds** — the frame walk's, after presence. `shown`:
    /// this widget and every ancestor are shown, as the walk worked out. `true` while any of them
    /// still moves.
    pub(crate) fn step_runs(&mut self, dt: f32, shown: bool) -> bool {
        self.runs
            .iter()
            .fold(false, |moving, run| run.step(dt, shown) | moving)
    }

    /// Whether this widget's tree changed and wants a layout pass.
    pub fn needs_layout(&self) -> bool {
        self.needs_layout.get() || self.bound.iter().any(crate::builders::Bound::is_dirty)
    }

    /// Clear the relayout flag — [`take_needs_layout`](crate::component::take_needs_layout) does
    /// this as it walks.
    pub fn clear_needs_layout(&self) {
        self.needs_layout.set(false);
    }

    /// **The pixels of a measure for this widget** — at its own font and its own size variant, the
    /// way the layout reads its padding: a theme measure written per size (`[widgets.tabs]
    /// underline_height = { small = "thin", normal = "medium" }`) gives this size's step, an `em`
    /// is a share of this font. For what paint draws that the layout does not place.
    ///
    /// ```ignore
    /// let thickness = self.base.resolve(BorderToken::Theme(measure!(widgets.tabs.underline_height)));
    /// ```
    pub fn resolve<S: heca_theme::Scale>(&self, token: heca_theme::Token<S>) -> f32 {
        use crate::style::SpaceExt as _;
        token.resolve_at(self.font, self.style.layout.size)
    }

    /// Whether the keyboard **focus ring** should draw: focused AND the focus is
    /// keyboard-driven ([`focus_visible`](crate::component::BaseFields::focus_visible)) — CSS
    /// `:focus-visible` semantics. A mouse click focuses a widget (so Enter/Space
    /// work, the caret shows, …) but sets `focus_visible = false`, so pointer
    /// users are not ringed; Tab/arrow navigation sets it `true` and the ring
    /// appears. Every widget gates its ring paint on this single definition
    /// (plus the theme's `show_focus_border` and its own disabled check).
    pub fn shows_focus_ring(&self) -> bool {
        self.focused_by_keyboard()
    }

    /// **Did this widget's focus arrive from the keyboard?** — `focused && focus_visible`, CSS
    /// `:focus-visible` semantics, and the one definition of that question.
    ///
    /// Two things read it, for the same reason, and neither should re-derive it:
    ///
    /// - [`shows_focus_ring`](Self::shows_focus_ring) — a click focuses without ringing.
    /// - [`wants_visible`](Component::wants_visible) — **pointing at something never scrolls it.**
    ///   A reveal exists to bring into view what the user cannot see, which is the keyboard's
    ///   case; what the mouse is on is visible by definition, and scrolling it moves it out from
    ///   under the pointer that asked. Clicking a row inside a scrolled region used to focus it,
    ///   which asked for a reveal, which centred it — so the first click only scrolled and the
    ///   second one did what you meant.
    pub fn focused_by_keyboard(&self) -> bool {
        self.focused.get_untracked() && self.focus_visible.get_untracked()
    }

    /// **Start hearing this widget close** — on the first tick, when every builder has run, so it
    /// listens to the `open` the widget ended up with (`.open(signal)` may have replaced it after
    /// `.on_close(..)` was written). It runs on the change from open to closed, whoever closed it.
    fn wire_on_close(&mut self) {
        if self.on_close_wired {
            return;
        }
        let Some(on_close) = self.on_close.clone() else {
            return;
        };
        self.on_close_wired = true;
        let open = self.open;
        // In the widget's scope: it stops listening when the widget goes.
        heca_reactive::with_scope(self.scope, || {
            heca_reactive::create_effect(move |was: Option<bool>| {
                let now = heca_reactive::SignalGet::get(&open);
                if was == Some(true) && !now {
                    on_close();
                }
                now
            });
        });
    }

    /// The rect an **inset state highlight** should cover — a hover tint, an active pill:
    /// [`bounds`](crate::component::BaseFields::bounds) pulled in by `inset` on each side, but
    /// **never further than this widget's own padding** on that side.
    ///
    /// The inset exists so a pill's rounded corners never contend with a rounded container's, and
    /// the space padding already reserves is enough for that. Past the padding it would be cutting
    /// into the content box, which is a highlight crossing the very thing it highlights: a row with
    /// no padding used to draw a pill *shorter than its own content*, leaving a badge sticking out
    /// above and below it.
    ///
    /// Every widget that draws an inset highlight asks here, so the rule holds for the next one
    /// too. **Advance this widget's presence, and finish the exit when it has played out.**
    ///
    /// An exit holds the surface on screen while it plays: [`Component::close`] leaves `visible`
    /// **true** so the frames can be drawn, and something has to take it down when the gesture
    /// ends. Nothing did. A surface with an exit animation therefore stayed `visible` forever after
    /// its first close — inert and invisible to the eye, but still up as far as every walk over the
    /// tree was concerned.
    ///
    /// What that cost: the exposé's cards kept being offered letters by `prefix+/` after it had
    /// been opened once and closed — a full-window target sitting over everything you could
    /// actually see.
    ///
    /// It lives beside `close` because it is the other half of that rule, and splitting them is
    /// how they came to disagree: two widgets had hand-written `presence.tick` and neither ended
    /// the exit, which is a rule in two call sites and therefore in the wrong place.
    pub fn tick_presence(&mut self, dt: f32) -> bool {
        // A widget that follows a host signal for focus catches up here, once a frame, for every
        // widget — see [`Base::follow_focus`].
        self.sync_focus_follow();
        self.wire_on_close();
        // Background work this widget shows has finished ([`layout_wake`](Self::layout_wake)).
        if self
            .arrived
            .as_ref()
            .is_some_and(|arrived| arrived.swap(false, std::sync::atomic::Ordering::AcqRel))
        {
            self.mark_needs_layout();
        }
        let previous_frame = self.presence.frame();
        let animating = self.presence.tick(dt);
        // **Exactly the frame an exit ends.** Asked of the presence rather than inferred from
        // "not open and not leaving", which is also true of a widget that was never up — and which
        // hid the whole tree on the first tick when it was tried that way.
        let finished_exit = self.presence.take_finished_exit();
        if previous_frame != self.presence.frame() || finished_exit {
            // A moving surface must invalidate itself even when another widget already
            // supplied a smaller damage region. Include the final frame that removes it.
            self.mark_needs_paint();
        }
        if finished_exit {
            heca_reactive::SignalUpdate::set(&self.visible, false);
        }
        animating
    }

    /// **Where this widget's content goes** — [`bounds`](crate::component::BaseFields::bounds) less
    /// its own border and padding on each side, the CSS content box. A widget that draws its own
    /// content (a label's text) draws it here: drawing into the whole box put a padded label's text
    /// against its left edge, so a letter given room on both sides sat to one side of it.
    pub fn content_rect(&self) -> Rectangle {
        let b = self.bounds;
        let l = &self.style.layout;
        let font = self.font;
        let border = f64::from(self.border_width(&crate::layout::laid_out().1));
        let (left, right) = (
            l.pad_left(font) as f64 + border,
            l.pad_right(font) as f64 + border,
        );
        let (top, bottom) = (
            l.pad_top(font) as f64 + border,
            l.pad_bottom(font) as f64 + border,
        );
        Rectangle::new(
            Point::new(b.loc.x + left, b.loc.y + top),
            Size::new(
                (b.size.w - left - right).max(0.0),
                (b.size.h - top - bottom).max(0.0),
            ),
        )
    }

    pub fn highlight_rect(&self, inset: f64) -> Rectangle {
        let b = self.bounds;
        let l = &self.style.layout;
        let font = self.font;
        let (left, right) = (
            inset.min(l.pad_left(font) as f64),
            inset.min(l.pad_right(font) as f64),
        );
        let (top, bottom) = (
            inset.min(l.pad_top(font) as f64),
            inset.min(l.pad_bottom(font) as f64),
        );
        Rectangle::new(
            Point::new(b.loc.x + left, b.loc.y + top),
            Size::new(
                (b.size.w - left - right).max(0.0),
                (b.size.h - top - bottom).max(0.0),
            ),
        )
    }
}

impl Default for Base {
    fn default() -> Self {
        Self::new()
    }
}

/// [`Event::Unmount`] fires from here, because this is the only moment the library can be sure a
/// widget is leaving: trees are values, and a rebuilt one drops the old one wholesale.
///
/// Only [`Base`] handlers see it — the widget around this base is already coming apart, so there
/// is nothing left to call `on_event` on. That is enough for what unmount is for: releasing what
/// the widget registered with the host (a drag id, a hint slot) at the moment the tree that
/// registered it goes away, instead of a range the host has to remember to prune.
impl Drop for Base {
    fn drop(&mut self) {
        if let Some(h) = self.handlers.as_mut()
            && h.has(EventKind::Unmount)
        {
            let _ = h.run(&Event::Unmount);
        }
        // Everything this widget followed stops listening with it.
        self.scope.dispose();
    }
}

/// **What a widget can say it shows** ([`Base::relayout_on`], [`Base::repaint_on`]): a signal it
/// holds, or a function reading the signals it depends on.
pub(crate) trait Watched {
    /// A function that reads it, so whoever runs it follows it.
    fn into_read(self) -> Box<dyn Fn()>;
}

impl<T: 'static> Watched for heca_reactive::Signal<T> {
    fn into_read(self) -> Box<dyn Fn()> {
        use heca_reactive::SignalWith;
        Box::new(move || self.with(|_| ()))
    }
}

impl<F: Fn() + 'static> Watched for F {
    fn into_read(self) -> Box<dyn Fn()> {
        Box::new(self)
    }
}

impl Base {
    /// **Whether this widget cuts what it holds to its box** — its
    /// [`Overflow`](crate::Overflow) is `Clip` or `Scroll`.
    ///
    /// Without it, content scrolled out of a [`ScrollRegion`](crate::widgets::ScrollRegion) stays
    /// clickable where it *would* have been: its bounds are real, it simply isn't drawn. **Three
    /// walks ask it**, and each one that forgets shows the same defect from a different angle:
    /// paint (the clip itself), input ([`hit_test`](crate::pointer::hit_test) — a row past the fold
    /// is not clickable) and the **picker** ([`hint`](crate::hint) — a row past the fold gets no
    /// letter, and its keycap is not drawn over the bars). A fourth walk over the tree asks it too.
    pub fn cuts_children(&self) -> bool {
        self.style.layout.cuts()
    }

    /// **`cut` opened on each axis this widget does not cut** — that axis takes `outer`'s extent,
    /// or the whole plane when nothing outside cuts. The one answer to "where is what it holds
    /// cut", asked by paint (with the clip in force), the pointer and the picker, so an axis left
    /// open is open for all three.
    pub fn cut_open_where_uncut(&self, cut: Rectangle, outer: Option<Rectangle>) -> Rectangle {
        let outer = outer.unwrap_or_else(crate::component::plane);
        let layout = &self.style.layout;
        let (x, w) = match layout.overflow_x.cuts() {
            true => (cut.loc.x, cut.size.w),
            false => (outer.loc.x, outer.size.w),
        };
        let (y, h) = match layout.overflow_y.cuts() {
            true => (cut.loc.y, cut.size.h),
            false => (outer.loc.y, outer.size.h),
        };
        Rectangle::new(
            heca_core::layout::Point::new(x, y),
            heca_core::layout::Size::new(w, h),
        )
    }
}

impl Base {
    /// **Its corner, in pixels** — its declared [`radius`](crate::style::Visual::radius) resolved
    /// against the theme and held to half its box, so `full` is a pill whatever its size. The one
    /// place a corner becomes pixels: its frame, its cut, its flash, its dim and its focus ring all
    /// read it.
    pub fn corner(&self, theme: &crate::theme::Theme) -> f32 {
        self.corner_at(theme, self.bounds.size)
    }

    /// **Its declared corner, on a box of `size` inside it** — the same reading as
    /// [`corner`](Self::corner), held to half of that box: a part it draws in its own shape (a
    /// toggle's knob in its track) rounds as it does.
    ///
    /// ```ignore
    /// let knob_corner = self.base.corner_at(cx.theme(), knob.size);
    /// ```
    pub fn corner_at(&self, theme: &crate::theme::Theme, size: heca_core::layout::Size) -> f32 {
        let half = (size.w.min(size.h) / 2.0) as f32;
        self.style
            .visual
            .radius
            .resolve_in(self.font, &theme.colors)
            .min(half.max(0.0))
    }
}
