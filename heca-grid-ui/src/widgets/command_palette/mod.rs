//! [`CommandPalette`] — a fuzzy command launcher with named search modes.
//!
//! [`Command`] supplies each row's data and callback. [`SearchModel`] owns matching, ranking and
//! per-scope history; the query is an [`Input`](crate::widgets::Input), and row text uses
//! [`Label`](crate::widgets::Label) children. Navigation comes from configurable [`WidgetIntent`]
//! events.
//!
//! Declare a mode and its rows once; named prefills and typed sigils share that declaration:
//!
//! ```
//! use heca_grid_ui::{Command, CommandPalette};
//! let open = heca_reactive::signal(true);             // yours: a key or a script writes it
//! let palette = CommandPalette::new()
//!     .mode(':', "command")
//!     .mode('!', "reports")
//!     .commands(vec![
//!         Command::new("Close", || {}).mode("command"),
//!         Command::new("Build report", || {}).mode("reports"),
//!     ])
//!     .query_in(Some("reports"), "build")
//!     .open(open);
//! ```
//!
//! The first mode is the default. No declared modes preserves a single list in the
//! search model's scope. Query edits select modes only through their leading sigil;
//! there is no separate live mode state. [`CommandPalette::query_in`] only composes
//! that query, with unknown names leaving the supplied text unchanged.
//!
//! Declarative Heca hosts open their native palette through the same action, for example:
//!
//! ```text
//! command_palette mode=pane query=nvim
//! ```
//!
//! There is no serialized `CommandPalette` widget kind. A described button emits that
//! action as an `Intent`; the native host supplies live rows and callbacks.
//!
//! **It is composed, not drawn**: an [`Overlay`](crate::widgets::Overlay) holds the query field
//! over a scrolling list of rows that follow the ranked results — see `view`. Nothing in the
//! palette positions, measures or hit-tests; mode declarations and named prefill live in `modes`.

use crate::component::{Base, Component, Event, Handled, WidgetIntent};
use crate::search::{Ranked, SearchAction, SearchModel};
use crate::style::WidgetSize;
use crate::widgets::{Glyph, KeyCap};
use heca_reactive::{Signal, SignalGet, SignalUpdate, signal};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

mod command;
mod metrics;
mod modes;
mod more_button;
mod row;
mod search;
mod source;
mod view;

pub use command::Command;

/// A fuzzy command launcher.
pub struct CommandPalette {
    base: Base,
    commands: Vec<Command>,
    source: Option<crate::builders::LiveValue<Vec<Command>>>,
    /// Sigil → scope, in declaration order; **the first declared is the default mode**, the one a
    /// query with no sigil is in.
    ///
    /// Empty means the palette has one mode — [`search`](Self::search)'s own scope, reachable
    /// without a sigil — which is exactly what a palette written before modes existed does.
    modes: Vec<(char, String)>,
    /// Builder input kept until a named mode can be resolved. The query field
    /// remains the sole mode selector; editing or replacing it clears this input.
    named_prefill: Option<(String, String)>,
    /// The value of the query [`Input`](crate::widgets::Input).
    query: crate::builders::Controlled<String>,
    /// Last applied inputs distinguish an edit or a close from a rebind.
    applied_query: String,
    was_open: bool,
    /// The query a history recall just wrote — the one change to the query that keeps the walk
    /// through the history going. Any other change (typed, completed, written by the host) is an
    /// edit and ends it.
    recalled: Option<String>,
    /// The selected row, as a position in the ranked results.
    selected: usize,
    /// The query field's placeholder — the field follows it.
    placeholder: Signal<String>,
    /// The tooltip of a row's ⋯ button when it opens a menu — see
    /// [`menu_tip`](CommandPalette::menu_tip).
    menu_tip: Signal<String>,
    /// How roomy the panel is — width and row count, never font. Set from the app's
    /// `[settings] command_palette_size`; the panel's body and list read it for their own size.
    panel_size: Signal<WidgetSize>,
    open: Signal<bool>,
    on_dismiss: Option<Box<dyn Fn()>>,
    /// What each row shows, by command index — read by the view to build a row.
    rows: Rc<RefCell<Vec<view::RowData>>>,
    /// The commands shown, in rank order, for the view's rows to follow.
    shown: Signal<Vec<(u64, usize)>>,
    /// Bumped when a changing list replaces the commands, so the rows are made again.
    generation: u64,
    /// The selected command, by index — what each row's "am I selected" reads.
    selected_command: Signal<Option<usize>>,
    /// The selected row by position — the list's selection, which the pointer moves too.
    list_selected: Signal<Option<usize>>,
    /// What a pointer did to a row since the last tick.
    picks: Signal<Option<view::Pick>>,
    /// Matching, ranking by past use, and the query history — **embedded, not implemented**. Every
    /// call below delegates; this widget owns no matcher and walks no history.
    search: SearchModel,
    /// The marks signal of each row's title label, so the match highlights can be moved on every
    /// keystroke without rebuilding a hundred labels.
    title_marks: Vec<Signal<Vec<usize>>>,
    /// The text of each row's title, in `commands` order — following the command's label, which may
    /// change (a pane's process, a rename); the palette reads them back when it ranks, so what is
    /// matched is what is shown.
    title_text: Vec<Signal<String>>,
    /// The marks signal of each row's description label, where it has one — what shows the query's
    /// match **in the description** for a mode that matches it
    /// ([`match_description_in`](Self::match_description_in)).
    desc_marks: Vec<Option<Signal<Vec<usize>>>>,
    /// Scopes whose rows are matched on their description as well as their title.
    describe_scopes: Vec<String>,
    /// What to do when a mode is entered ([`on_mode_enter`](Self::on_mode_enter)), by scope.
    mode_enter: Vec<modes::ModeEnter>,
    /// The scope the open palette was last seen in, so entering is announced once, not on every
    /// key.
    entered: std::cell::RefCell<Option<String>>,
    /// What the panel is built from.
    view: Rc<RefCell<view::ViewState>>,
}

#[heca_grid_ui_macros::props]
impl CommandPalette {
    /// A new, empty (closed) palette.
    pub fn new() -> Self {
        // A layer on the window wherever it is written (`position: fixed`): it takes no room in
        // the page that declares it, the overlay inside centres the panel in the window, and where
        // it covers nothing the pointer passes through to the page.
        let mut base = Base::viewport_layer();
        let open = base.open;
        let placeholder = signal(String::from("Type a command…"));
        let menu_tip = signal(String::from("Open context menu"));
        let query = crate::builders::Controlled::new(String::new());
        let rows = Rc::new(RefCell::new(Vec::new()));
        let shown = signal(Vec::new());
        let selected_command = signal(None);
        let list_selected = signal(None);
        let picks = signal(None);
        let panel_size = signal(WidgetSize::Normal);
        let view = view::ViewState {
            rows: rows.clone(),
            results: shown,
            selected: selected_command,
            list_selected,
            picks,
            size: panel_size,
            open: base.scoped(|| signal(open)),
            query: query.signal(),
            placeholder,
            menu_tip,
        };
        let view = Rc::new(RefCell::new(view));
        Self::attach_panel(&mut base, &view);
        Self {
            base,
            commands: Vec::new(),
            source: None,
            applied_query: String::new(),
            was_open: open.get_untracked(),
            modes: Vec::new(),
            named_prefill: None,
            query,
            recalled: None,
            selected: 0,
            placeholder,
            menu_tip,
            panel_size,
            open,
            on_dismiss: None,
            rows,
            shown,
            generation: 0,
            selected_command,
            list_selected,
            picks,
            search: SearchModel::detached("command"),
            title_marks: Vec::new(),
            title_text: Vec::new(),
            desc_marks: Vec::new(),
            describe_scopes: Vec::new(),
            mode_enter: Vec::new(),
            entered: Default::default(),
            view,
        }
    }

    /// **The commands** — a list, or one that changes (a `Signal<Vec<Command>>`, a function
    /// reading signals: the query's own signal, for rows that depend on what is typed). A list that
    /// changes is followed: its rows are made again, the query field keeps its focus and editing.
    ///
    /// Each row is composed, like everything else in the palette: an
    /// [`Icon`](crate::widgets::Icon), a title [`Label`](crate::widgets::Label) and a description
    /// `Label` (the cut, the reflow and the match marks are theirs), its bindings as
    /// [`Keycap`](crate::widgets::Keycap)s, and the selection is the [`List`](crate::widgets::List)'s.
    /// Only the rows on screen are built. A command lists in its own mode
    /// ([`Command::mode`]); one that names none lists in the default mode.
    ///
    /// ```
    /// use heca_grid_ui::{Command, CommandPalette};
    /// let query = heca_reactive::signal(String::new());
    /// let palette = CommandPalette::new()
    ///     .query(query)
    ///     .commands(move || {
    ///         use heca_reactive::SignalGet as _;
    ///         vec![Command::new(format!("Open {}", query.get()), || {})]
    ///     });
    /// ```
    #[heca_grid_ui_macros::host_only("a composed list, not a scalar — built from children")]
    pub fn commands(mut self, list: impl crate::builders::IntoLive<Vec<Command>>) -> Self {
        let list = list.into_live();
        self.replace_commands(list.now_untracked());
        self.source = (!list.is_fixed()).then_some(list);
        crate::component::reaction::rebind(&mut self);
        self
    }

    /// Put `commands` in place of the ones shown: their rows are made again, under the same query.
    fn replace_commands(&mut self, commands: Vec<Command>) {
        let previous = self.selection();
        for title in &self.title_text {
            self.base.stop_following(title);
        }
        self.commands.clear();
        self.rows.borrow_mut().clear();
        self.title_marks.clear();
        self.title_text.clear();
        self.desc_marks.clear();
        // New commands under the same indices: the rows are made again, not kept.
        self.generation += 1;
        for command in commands {
            self.push_command(command);
        }
        self.selected = self.selected.min(self.results().len().saturating_sub(1));
        self.sync_marks();
        self.sync_initial_selection();
        self.restore_selection(previous);
        self.sync_view();
    }

    fn push_command(&mut self, c: Command) {
        let title = signal(String::new());
        c.label.clone().show_in(title, &self.base);
        let title_marks = signal(Vec::new());
        let description_marks = signal(Vec::new());
        self.title_text.push(title);
        self.title_marks.push(title_marks);
        self.desc_marks
            .push(c.description.is_some().then_some(description_marks));
        self.rows.borrow_mut().push(view::RowData {
            title,
            title_marks,
            description: c.description.clone().map(|text| (text, c.description_path)),
            description_marks,
            detail: c.detail.clone(),
            icon: c.icon,
            chords: c.chords.clone(),
            trailing: c.trailing.clone(),
            content: c.content.clone(),
            menu: c.menu.clone(),
        });
        self.commands.push(c);
    }
    /// How roomy the panel is: `Small` / `Normal` / `Large` decide its **maximum width and how many
    /// rows it shows**, and nothing else — the text stays at reading size at every size, which is
    /// why this is its own property rather than [`LayoutExt::size`](crate::builders::LayoutExt::size),
    /// whose font scaling would cascade through the whole panel.
    ///
    /// Whatever the variant, the panel never exceeds `PANEL_VIEWPORT_FRAC` of the window, so a
    /// small screen is safe by construction.
    #[heca_grid_ui_macros::prop]
    pub fn panel_size(self, size: WidgetSize) -> Self {
        self.panel_size.set(size);
        self
    }

    /// **The tooltip of a row's ⋯ button** when it opens the row's menu (a row with one entry names
    /// that entry instead) — a fixed text, or one that changes. Default: `"Open context menu"`.
    ///
    /// HTML `title` on the ⋯ button.
    #[heca_grid_ui_macros::prop]
    pub fn menu_tip(mut self, text: impl crate::builders::IntoLive<String>) -> Self {
        text.into_live().layout_in(self.menu_tip, &mut self.base);
        self
    }

    /// **The empty-query placeholder** — a fixed text, or one that changes (a `Signal<String>`, a
    /// function reading signals), which the query field follows with nothing rebuilt: a palette
    /// whose hint names the list it is in changes the hint, not the field.
    ///
    /// HTML `placeholder`.
    #[heca_grid_ui_macros::prop]
    pub fn placeholder(mut self, text: impl crate::builders::IntoLive<String>) -> Self {
        text.into_live().layout_in(self.placeholder, &mut self.base);
        self
    }

    /// **What opens the palette** — your `Signal<bool>`, or the name of the action that opens it
    /// (`.open("palette.open")`: a key, RPC, a plugin). It closes itself on its dismiss key, a
    /// choice or a click outside, and writes your signal `false` when it does. The same `.open`
    /// every surface takes — see [`IntoOpen`](crate::builders::IntoOpen).
    #[heca_grid_ui_macros::prop]
    pub fn open(self, by: impl crate::builders::IntoOpen) -> Self {
        let own = self.open;
        by.into_open().apply(own, Self::follow_open, self)
    }

    /// **The query** — a text it opens with, or your `Signal<String>`, shared both ways: typing
    /// writes it, and writing it is an edit the palette hears as it hears typing. A text given
    /// after your signal is written into it, as typing would be: your signal keeps following. Its
    /// sigil is how a
    /// caller opens the palette **in a mode**: `"@"` is the pane list, `"@nvim"` is the pane list
    /// already narrowed.
    ///
    /// [`Self::query_in`] composes this string from a mode name using the declared
    /// sigils. Both builders set this same field; there is no separate live mode.
    #[heca_grid_ui_macros::prop]
    pub fn query(mut self, text: impl crate::builders::IntoLive<String>) -> Self {
        self.named_prefill = None;
        let text = text.into_live();
        if text.is_fixed() {
            self.query.signal().set(text.now_untracked());
        } else {
            self.query.control(text, &self.base);
        }
        self.applied_query = self.query_text();
        // Mark, place the selection and reflow now, so this does not depend on being called before
        // `open` — properties are order-independent, and a mode set after it would otherwise paint
        // the wrong list once.
        self.sync_marks();
        self.sync_initial_selection();
        self.sync_view();
        self.announce_mode();
        self
    }

    /// Set the initial open state.
    #[heca_grid_ui_macros::prop]
    pub fn default_open(mut self, open: bool) -> Self {
        self.open.set(open);
        self.base.presence.assume_open(open);
        self.was_open |= open;
        // Mark the matches for the (empty) query now, so the first paint is not a frame behind, and
        // place the selection on whichever row asked to start there.
        self.sync_marks();
        self.sync_initial_selection();
        self.sync_view();
        self.announce_mode();
        self
    }

    /// The search memory this palette ranks and recalls from — a host-owned store, so what the user
    /// has searched and chosen survives the palette being rebuilt on every open.
    ///
    /// Unset, the palette gets a private store: it behaves identically, it simply forgets.
    #[heca_grid_ui_macros::host_only("a shared model, not a scalar")]
    pub fn search(mut self, model: SearchModel) -> Self {
        self.search = model;
        self
    }

    /// Observe user cancellation. Accepting a command closes without a dismissal callback.
    #[heca_grid_ui_macros::host_only("an intent callback in a description")]
    pub fn on_dismiss(mut self, callback: impl Fn() + 'static) -> Self {
        self.on_dismiss = Some(Box::new(callback));
        self
    }

    fn dismiss(&mut self) {
        self.close();
        if let Some(callback) = &self.on_dismiss {
            callback();
        }
    }

    fn is_open(&self) -> bool {
        self.open.get_untracked()
    }

    /// Whether its panel is on screen — open, or still dissolving after it closed.
    fn panel_shown(&self) -> bool {
        self.base.children.iter().any(|panel| panel.is_shown())
    }

    /// The current query text (read from the [`Input`](crate::widgets::Input)).
    fn query_text(&self) -> String {
        self.query.current()
    }
}

#[crate::lifecycle]
impl CommandPalette {
    fn on_mount(&self) {
        use heca_reactive::Initial;
        crate::component::reaction::on_mount_before_measure(self, |palette, bindings| {
            let open = palette.view.borrow().open;
            bindings.follow(
                Initial::Run,
                move || open.get().get(),
                |palette, open| {
                    if std::mem::replace(&mut palette.was_open, open) && !open {
                        palette.reset();
                    }
                },
            );
            let query = palette.query.signal();
            bindings.follow(Initial::Run, move || query.get(), Self::apply_query);
            if let Some(source) = palette.source.clone() {
                bindings.follow(
                    Initial::Run,
                    move || source.now(),
                    |palette, commands| {
                        if palette.commands != commands {
                            palette.replace_commands(commands);
                        }
                    },
                );
            }
            let selected = palette.list_selected;
            bindings.follow(
                Initial::Skip,
                move || selected.get(),
                |palette, _| {
                    if palette.is_open() {
                        palette.follow_pointed();
                    }
                },
            );
            let picks = palette.picks;
            bindings.follow(
                Initial::Skip,
                move || picks.get(),
                |palette, _| {
                    if palette.is_open() {
                        palette.take_pick();
                    }
                },
            );
        });
    }
}

impl CommandPalette {
    /// Follow the last declared source without keeping the old one subscribed.
    fn follow_open(mut self, open: Signal<bool>) -> Self {
        self.was_open |= open.get_untracked();
        self.open = open;
        self.base.bind_open(open);
        self.view.borrow().open.set(open);
        if let Some(surface) = crate::component::wrapped_surface::surface_mut(&mut self.base) {
            surface.follow_open(open);
        }
        self
    }

    /// **The palette's one child, its panel — built the first time it is needed**: the first
    /// layout, or the first event, whichever comes first, when every builder has run. So the panel
    /// is built once, on the `open` the palette ended up following, and nothing is built again or
    /// reached into to change it. (The same door as any child that follows a value: a list of one.)
    fn attach_panel(base: &mut Base, view: &Rc<RefCell<view::ViewState>>) {
        let view = view.clone();
        crate::component::wrapped_surface::attach(base, move || view::view(&view.borrow()));
    }
}

impl Default for CommandPalette {
    fn default() -> Self {
        Self::new()
    }
}

#[crate::widget]
impl Component for CommandPalette {
    crate::builders::retain_value!(query => restore_palette);

    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    /// On screen while open, **and while its panel is still dissolving after it closed** — closed
    /// alone, the walk would stop drawing it and the panel's exit would never be seen.
    fn is_shown(&self) -> bool {
        self.base.visible.get_untracked() && (self.is_open() || self.panel_shown())
    }
    /// **Its arrival and exit are its panel's** — the palette itself has no animation, so a host
    /// asking whether it is still leaving (to keep its layer drawn) is answered by the panel that
    /// is.
    fn wraps_surface(&self) -> bool {
        true
    }

    fn remeasure(&mut self) {
        self.sync_view();
    }

    fn on_event(&mut self, ev: &Event) -> Handled {
        // A click on a row bubbles here after the row recorded it: act on it now, not a frame late.
        if self.is_open() && matches!(ev, Event::Click(_)) && self.take_pick() {
            return Handled::Yes;
        }
        Handled::No
    }

    fn on_event_capture(&mut self, ev: &Event) -> Handled {
        if !self.is_open() {
            return Handled::No;
        }
        match ev {
            Event::Widget(WidgetIntent::Dismiss) => {
                self.dismiss();
                Handled::Yes
            }
            Event::Widget(WidgetIntent::Activate) => {
                self.run_selected();
                Handled::Yes
            }
            Event::Widget(WidgetIntent::MenuDown) => {
                self.select_next();
                Handled::Yes
            }
            Event::Widget(WidgetIntent::MenuUp) => {
                self.select_prev();
                Handled::Yes
            }
            Event::Widget(WidgetIntent::Complete) => self.complete_selected(),
            // **Tab completes before it traverses.** The keymap offers a plain key raw first, and
            // the overlay the palette sits in takes a raw Tab to move focus — so `complete = "Tab"`
            // would never reach the palette. A selected row with a completion takes it here;
            // anything else passes on to the overlay's traversal, as the config promises
            // ("complete a selected suggestion; otherwise normal focus traversal").
            Event::Key {
                key: crate::component::GridKey::Tab,
                pressed: true,
            } if !crate::event::modifiers().shift => self.complete_selected(),
            Event::Widget(
                intent @ (WidgetIntent::MenuHistoryUp | WidgetIntent::MenuHistoryDown),
            ) => {
                let (sigil, scope, query) = self.active();
                let recalled = self.search.with_scope(scope).handle(*intent, &query);
                if let SearchAction::SetQuery(text) = recalled
                    && text != query
                {
                    // The palette hears it as it hears every change to the query, told it was a
                    // recall so the walk goes on.
                    let text = Self::with_sigil(sigil, &text);
                    self.recalled = Some(text.clone());
                    self.query.signal().set(text);
                }
                Handled::Yes
            }
            _ => Handled::No,
        }
    }
}
