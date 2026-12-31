//! Composition, slots and paths to children.

use super::*;

/// The area a [`one_child`](Base::one_child) widget's own children are: itself.
const ONE_CHILD: &str = "";

/// **A slot that holds one thing, which every `child` adds to** — a resizable's content: one box
/// placed in its holder's `area`, or a column holding them once there are several
/// ([`Base::added_to_one`]). A lone box answers to the slot's area while it is the content, and has
/// its own back when a later `child` puts it in the column.
pub(crate) struct OneSlot {
    area: &'static str,
    /// The area the lone box named itself before it was placed as the content.
    lone_area: Option<Option<String>>,
}

impl OneSlot {
    pub(crate) fn new(area: &'static str) -> Self {
        Self {
            area,
            lone_area: None,
        }
    }

    /// **Add `children` to the one thing `holder` holds here**, kept first among its parts.
    pub(crate) fn add(&mut self, holder: &mut Base, children: impl crate::builders::IntoChildren) {
        use crate::builders::PlaceExt as _;
        let parts = &mut holder.children;
        let held = parts
            .iter()
            .position(|part| part.base().grid_area.as_deref() == Some(self.area))
            .map(|at| parts.remove(at))
            .map(|mut held| {
                if let Some(area) = self.lone_area.take() {
                    held.base_mut().grid_area = area;
                }
                held
            });
        if let Some(content) = Base::added_to_one(held, children) {
            if !content.base().implicit_slot_column {
                self.lone_area = Some(content.base().grid_area.clone());
            }
            parts.insert(0, content.area(self.area));
        }
    }
}

impl Base {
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
    /// // DockFrame declares a single header action slot in dock_frame/mod.rs.
    /// base.single_content_area(Self::ACTIONS, HEADER_ACTIONS_AREA)
    /// self.child_in_slot(Self::ACTIONS, menu)   // in place of what was there
    /// ```
    pub fn single_content_area(self, name: &'static str, area: &'static str) -> Self {
        self.slot_area(Some(name), area, true)
    }

    /// **Its children are one thing** — a layer's panel, a list's one row template: a new child
    /// replaces the last, children that followed a value included, through the same door every
    /// child takes ([`fill_content`](Self::fill_content)). Said once, in the widget's constructor;
    /// no builder of its own clears or pushes.
    ///
    /// ```ignore
    /// let base = Base::new().one_child();
    /// self.base.fill_content(None, panel);   // in place of the last panel
    /// ```
    pub fn one_child(self) -> Self {
        self.slot_area(None, ONE_CHILD, true)
    }

    /// **Children given where one thing goes** — a layer's panel, a resizable's content — as one
    /// box the holder can size and place: the child itself when it is one (a `View` is, through
    /// its root), else a column holding them — several, a list that follows a value, or one with
    /// no box of its own. `None` when nothing was given. The one answer, so no widget and no
    /// description counts what it was handed.
    pub(crate) fn one_of(
        children: impl crate::builders::IntoChildren,
    ) -> Option<crate::WidgetModel> {
        Self::added_to_one(None, children)
    }

    /// **More children for the one thing a slot holds** — [`one_of`](Self::one_of) what it held
    /// and `children` together, in that order: a `child` that follows another adds to it, as on
    /// any parent.
    pub(crate) fn added_to_one(
        held: Option<crate::WidgetModel>,
        children: impl crate::builders::IntoChildren,
    ) -> Option<crate::WidgetModel> {
        let mut column = match held {
            Some(column) if column.base().implicit_slot_column => column,
            held => {
                let mut column = crate::widgets::Flex::slot_column();
                column.base_mut().children.extend(held);
                column
            }
        };
        let body = column.base_mut();
        children.attach(body);
        let is_a_box = |child: &crate::WidgetModel| {
            !child.base().is_contents() || child.base().view_name().is_some()
        };
        if body.bound.is_empty() && body.children.len() <= 1 && body.children.iter().all(is_a_box) {
            return body.children.pop();
        }
        Some(column)
    }

    /// **No box of its own until its author gives it one** (CSS `display: contents`) — what a
    /// wrapper that only adds behaviour to what it holds says in its constructor. Its children are
    /// added as any container's are.
    pub(crate) fn contents(mut self) -> Self {
        self.own_display = super::OwnDisplay::Contents;
        self
    }

    /// **Whether it has no box of its own** (CSS `display: contents`): what it holds is laid out in
    /// its parent. What its author wrote in [`display`](crate::builders::LayoutExt::display), else
    /// what the widget is — and always for a placed `View`, whose own properties go to its root.
    pub fn is_contents(&self) -> bool {
        match self.own_display {
            super::OwnDisplay::View(_) => true,
            own => self
                .style
                .layout
                .display
                .map_or(own == super::OwnDisplay::Contents, |display| {
                    display == crate::style::Display::Contents
                }),
        }
    }

    /// **The placed `View` it is**, by name — `None` for any other widget. Its own properties are
    /// laid on its `render()`'s root.
    pub(crate) fn view_name(&self) -> Option<&'static str> {
        match self.own_display {
            super::OwnDisplay::View(name) => Some(name),
            _ => None,
        }
    }

    /// **The boxes it lays out, in the order it lays them out** — its children in the flow, each
    /// one with no box of its own replaced by the boxes it holds (CSS `display: contents`), sorted
    /// by their `order`; each with its path from here. The one answer for every walk that asks
    /// what a box holds as the layout sees it: a region's rows, the reach of its content, the runs
    /// of text on a row's line.
    pub(crate) fn laid_out_boxes(&self) -> Vec<(Vec<usize>, &crate::WidgetModel)> {
        fn gather<'a>(
            base: &'a Base,
            path: &mut Vec<usize>,
            boxes: &mut Vec<(Vec<usize>, &'a crate::WidgetModel)>,
        ) {
            for (index, child) in base.children.iter().enumerate() {
                if !crate::component::is_in_flow(child.as_ref()) {
                    continue;
                }
                path.push(index);
                if child.base().is_contents() {
                    gather(child.base(), path, boxes);
                } else {
                    boxes.push((path.clone(), child));
                }
                path.pop();
            }
        }
        let mut boxes = Vec::new();
        gather(self, &mut Vec::new(), &mut boxes);
        let order = |(_, laid): &(Vec<usize>, &crate::WidgetModel)| laid.base().style.layout.order;
        crate::order::sort_in_order(&mut boxes, order);
        boxes
    }

    /// Whether a parent's child lookup continues through this node: one with no box of its own, or
    /// the column [`one_of`](Self::one_of) holds a list in, which does not own its members.
    pub(crate) fn projects_children(&self) -> bool {
        self.is_contents() || self.implicit_slot_column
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
        self.follow_area(path)
    }

    pub(crate) fn single_slot(&self, slot: Option<&str>) -> bool {
        self.content_areas
            .iter()
            .any(|declared| declared.slot == slot && declared.single)
    }

    pub(crate) fn content_end(&mut self, slot: Option<&str>) -> (&mut Base, usize) {
        let before = self
            .content_areas
            .iter()
            .find(|declared| declared.slot == slot && declared.before)
            .map(|declared| declared.area);
        let part = self.content_mut(slot);
        let end = before
            .and_then(|area| {
                part.children
                    .iter()
                    .rposition(|c| c.base().grid_area.as_deref() == Some(area))
            })
            .unwrap_or(part.children.len());
        (part, end)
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
        let single = self.single_slot(slot);
        let (part, at) = self.content_end(slot);
        if single {
            part.children.clear();
            part.bound.clear();
        }
        match (at < part.children.len()).then_some(at) {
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
        // A slot can receive deferred content after the initial render walk.
        if let Some(owner) = part.render_scope.clone() {
            for child in &mut part.children {
                owner.own(child.as_mut());
            }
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

    /// Find a part through placed views, preferring the nearest declaration
    /// over a same-named area inside any child component.
    pub fn nearest_part_mut(&mut self, name: &str) -> Option<&mut Base> {
        let path = self.nearest_area(name)?;
        Some(self.follow_area(path))
    }

    fn follow_area(&mut self, path: Vec<usize>) -> &mut Base {
        path.into_iter()
            .fold(self, |base, step| base.children[step].base_mut())
    }

    /// A part owned by this container, without crossing into a nested component's template.
    pub(crate) fn child_in_area(&mut self, name: &str) -> Option<&mut crate::WidgetModel> {
        self.children
            .iter_mut()
            .find(|child| child.base().grid_area.as_deref() == Some(name))
    }

    /// **The child one step of a recorded path goes into** — for a walker that descends a path
    /// itself, one level at a time, doing something at each (delivering, bubbling). A part is
    /// found by its area or its key, never by this; [`node_at`]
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
}
