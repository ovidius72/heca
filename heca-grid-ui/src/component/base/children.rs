//! Composition, slots and paths to children.

use super::*;

/// The area a [`one_child`](Base::one_child) widget's own children are: itself.
const ONE_CHILD: &str = "";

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

    /// Find a part through transparent views, preferring the nearest declaration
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
