//! Construction and release of a widget's base.

use super::*;

impl Base {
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
