//! Chrome **providers** — the built-in (later WASM-backed) contributors of chrome
//! content.
//!
//! A provider never mutates app state directly: it reads through
//! [`ChromeCtx`] selectors, reacts to events, and dispatches actions. It declares placement metadata and builds a
//! [`Contribution`] model; the
//! [`ChromeHost`](crate::chrome::ChromeHost) owns mounting, ordering, and moves.
//!
//! **A dock's controller, not a component — and why.** A [`Provider`] is what a dock **is and
//! does**, not what it looks like:
//! - an identity: [`id`](Provider::id) (this dock, unique) and [`kind`](Provider::kind) (its type —
//!   the namespace of its config and actions);
//! - a life: the runtime keeps its `on_mount` result as long as this placement exists;
//! - what the host needs to place it: its title, the regions it accepts, whether it moves or folds,
//!   and whether the user may add more of its kind from the config ([`spawn`](Provider::spawn));
//! - and its look — [`build_contribution`](Provider::build_contribution), which returns the widgets
//!   it shows. **That content is the component**, written in THE SYNTAX like every other widget.
//!
//! The dock is the long-lived thing and its UI is built from it again and again — every time the
//! window rebuilds the region, and again when a reload makes the dock anew — so the two are kept
//! apart: the provider holds identity and behaviour, the widgets it builds hold the look. Its
//! cursor, scroll and focus live in the window's shared state by its id, not in the provider, which
//! is why a dock made again finds them.
//!
//! **How it works.**
//! 1. Write a type and implement [`Provider`] for it; build its content in `build_contribution`.
//! 2. Add it with [`regions`](crate::chrome::regions)`("sidebar.left").append(|| MyDock::new("id"))`.
//! 3. The host seats it where the user's `[[docks]]` says (else where the call said).
//! 4. On mount or content invalidation the host calls `build_contribution` and wraps its body
//!    with keyboard focus, pick letters and its share. Moving or reordering the dock alone
//!    transfers those widgets rather than calling the provider to build them again.
//! 5. Taken out (`remove`, `"none"` on a reload), the dock is dropped and its subscriptions with it.
//!
//! Acting on a dock from elsewhere goes through its id — the `chrome.container.*` actions, the
//! actions it declared, `regions(..).remove(id)` — or through a signal its author kept. A handle to
//! an added dock is planned.

// The provider trait and facade are the seam first-party providers and the planned plugin bridge
// implement; parts have no caller in the app yet.
#![allow(dead_code)]

mod actions;
pub(crate) mod workspaces;

pub(crate) use actions::{
    SEAT_ARG, bind_provider_keybindings, emit_queued, owning_mount, register_provider_actions,
};

use crate::chrome::{
    ChromeEvent, ChromeIntentEmitter, ChromeSubscription, ContextMenuContribution, Contribution,
    RegionSet, SharedChromeState,
};
use crate::host::{App, StateView};
use heca_grid_ui::theme::Theme as GuiTheme;

pub use workspaces::WorkspacesContainerProvider;

/// A contributor of chrome content. A dock with lifecycle work marks this implementation
/// `#[heca::provider]` and declares `#[heca_grid_ui::lifecycle] impl MyDock` separately.
/// Without hooks, implement only the provider trait. A parent only places the provider.
pub trait Provider {
    /// Stable identity of this **placement** — also the `ContainerId` when it contributes a
    /// container.
    ///
    /// Everything that belongs to one seating keys off this: the cursor, the scroll offset, whether
    /// it holds chrome focus. Place the same container twice and there are two of these.
    fn id(&self) -> &str;

    /// The component **type** — the config namespace (`[keys.docker]`) and the identity its
    /// declared actions belong to.
    ///
    /// Distinct from [`id`](Provider::id) on purpose: bindings and
    /// declared actions belong to the *type*, so writing them once covers every placement, while
    /// scroll position and chrome focus belong to each *mount*. `Hero::new()` twice is two instances
    /// of one type, not two components.
    ///
    /// The cursor is not: the host keeps one per mount, so two placements of one component each
    /// keep their own.
    ///
    /// Defaults to `id()`, which is right for a container that is only ever seated once and keeps
    /// the single-placement case free of ceremony.
    fn kind(&self) -> &str {
        self.id()
    }

    /// **Another dock of this kind, under `id`** — what lets the user's `[[docks]]` add one more,
    /// with an entry naming this kind and an id no code added:
    ///
    /// ```toml
    /// [[docks]]
    /// name = "workspaces"
    /// id = "workspaces.2"        # a second workspaces dock, made from this
    /// location = "sidebar.left"
    /// ```
    ///
    /// `None` (the default): this kind is placed only by code, and such an entry does nothing.
    fn spawn(&self, id: &str) -> Option<Box<dyn Provider>> {
        let _ = id;
        None
    }

    /// Regions this provider's contribution may be placed in. Where it starts is not the dock's to
    /// say: `[[docks]]` in the user's config and `regions(..)` in code place it.
    fn supported_regions(&self) -> RegionSet;

    /// Human title (rail/tab label, move menu).
    fn title(&self) -> &str;

    /// Host-level move/reorder allowed?
    fn movable(&self) -> bool {
        true
    }

    /// Collapsible within its region shell?
    ///
    /// (How much of its region a container takes is not asked here. The container says it on the
    /// body it builds, with `.flex(n)` like any widget.)
    fn collapsible(&self) -> bool {
        true
    }

    /// Does this container do anything with chrome keyboard focus **beyond scrolling**?
    ///
    /// Every container can be focused and scrolled — that needs nothing from the provider. This
    /// answers the further question of whether the dock has its own keyboard navigation once it holds
    /// focus (the workspaces tree's cursor, a list's selection), which only the provider knows.
    ///
    /// It is what `sidebar_focus` looks for: with no navigable dock mounted there is nothing to
    /// navigate, so the action does nothing instead of expanding an empty container.
    /// Default `false` — a container that merely displays and scrolls says nothing.
    fn keyboard_navigable(&self) -> bool {
        false
    }

    /// Build the contribution model. Called on mount and on each invalidation —
    /// the **render seam**.
    fn build_contribution(&self, ctx: &ChromeCtx<'_>) -> Contribution;

    /// Context-menu entries this provider contributes (context-menu-5). Declares *where*
    /// (`context_path`) and *what* (`build`) — never *when*: the host decides that, opening the menu
    /// on right-click / `prefix+>` and merging every provider for that path by `order`, so these
    /// entries slot **between** the built-ins.
    ///
    /// Separate from [`build_contribution`](Provider::build_contribution) — which returns the one
    /// *mounted body* — because a provider commonly wants both a container **and** menu entries on
    /// its rows. Returns as many contributions as it likes, on as many paths as it likes.
    /// Default: none.
    fn context_menus(&self, _ctx: &ChromeCtx<'_>) -> Vec<ContextMenuContribution> {
        Vec::new()
    }

    /// Opaque macro declaration, not a lifecycle callback.
    #[doc(hidden)]
    fn intrinsic_hooks(&self) -> heca_grid_ui::component::intrinsic::Declaration<'_> {
        Default::default()
    }

    /// What this component **declares** — and nothing more.
    ///
    /// Only what nothing else can do: the selection-dependent semantics that are the component's
    /// own ("restart *this* container", "delete *this* note"). Everything else it wants is an
    /// action that already exists, which it *binds* rather than redeclares — a component's keymap
    /// can name any action id, built-in or its own.
    ///
    /// **The test for whether an action is yours** — mechanical, and the clearest
    /// statement of the rule:
    ///
    /// > **Remove this component. Does the action still make sense?**
    /// > **Yes** → it is the app's. Bind it here; do not declare it.
    /// > **No** → it is yours. Declare it.
    ///
    /// `workspaces.cursor_up` fails the test — delete the dock and there is no cursor, so no
    /// meaning. `workspace_next` passes it: it switches the session's active workspace, which exists
    /// whether or not anything displays it, so the workspaces dock **binds** it rather than owning
    /// it. So do `create_workspace`, `zoom_column`, `close` and `next_pane`.
    ///
    /// The test also separates two actions that a name can hide: *"switch the active workspace"*
    /// survives the deletion and is the app's; *"move my cursor to the next workspace row"* does not
    /// and would be this component's. Same words, different owners.
    ///
    /// **There is no generic verb set**. An inherited
    /// up/down/select/toggle vocabulary would be dead weight for a container showing one number, so
    /// an empty list is a real and common answer — hence the default. Conventional ids (`up`,
    /// `down`, `activate`, `remove`, `add`) are encouraged so docks agree in practice, never
    /// enforced in code.
    ///
    /// The declaration alone buys the palette entry, the icon and label, `describe-action` and RPC,
    /// the `prefix+/` hint, and the central destructive-confirm gate — because these metas join the
    /// same `ActionCatalog` the built-ins do.
    fn actions(&self) -> Vec<crate::actions::ActionMeta> {
        Vec::new()
    }

    /// Keys this component asks for, as `(action id, combo(s))` — **the plugin path**.
    ///
    /// **Empty for anything shipped with heca, and that is the point.** A core component writes its
    /// keys in `keybindings.default.toml` under `[[keys.component]]`, where they sit beside every
    /// other binding, `--show-keys` finds them, and the user edits them in one place. Declaring them
    /// in code as well would be a second copy of the file that nothing compares against — which is
    /// exactly what `ActionMeta::default_binding` was, and why it is gone.
    ///
    /// A **plugin** has no entry in that merge, so this is its only way in. Whatever the user's file
    /// says still wins: a registration never overwrites a combo the config already bound, and never
    /// adds a second key to an action the user has rebound.
    fn keybindings(&self) -> Vec<(String, String)> {
        Vec::new()
    }

    /// Run one of this component's declared actions.
    ///
    /// **One entry point, not one closure per action**, for four
    /// reasons that all point the same way:
    ///
    /// - it is the shape a WASM component is *forced* into — an id plus args crosses a boundary, a
    ///   closure does not — so native and plugin components stay one design;
    /// - `&self` is available, because the host is calling **into** the component; a closure
    ///   registered at mount outlives `actions()` and has to hoist everything it needs into `Rc`s;
    /// - a raw `DynHandler` is `Fn(&mut AppState, …)` — full mutable
    ///   app state, which a provider must never do. [`ProviderCx`] is read + emit, so the contract is
    ///   enforced by the type rather than by discipline;
    /// - "which placement?" is answered once, by the host, instead of captured per closure.
    ///
    /// Returning [`Handled::No`](heca_grid_ui::Handled::No) is a legitimate **silent decline** —
    /// nothing selected, nothing to act on — not an error.
    fn perform(
        &self,
        _action: &str,
        _args: &crate::chrome::Intent,
        _cx: &mut ProviderCx<'_>,
    ) -> heca_grid_ui::Handled {
        heca_grid_ui::Handled::No
    }
}

impl heca_grid_ui::component::intrinsic::Definition for Box<dyn Provider> {
    fn intrinsic_hooks(&self) -> heca_grid_ui::component::intrinsic::Declaration<'_> {
        Provider::intrinsic_hooks(self.as_ref())
    }
}

/// A bundle of resources for one placement. An intrinsic hook may also return its
/// subscription directly, or a tuple of resources belonging to its mount.
#[derive(Default)]
pub struct ProviderHandles {
    pub subscriptions: Vec<ChromeSubscription>,
    /// Dynamic-action handles for everything this mount **declared**, so its actions die with it.
    ///
    /// Unlike the subscriptions beside them these cannot retire themselves on `Drop`: retiring an
    /// action needs the registry *and* the catalog, which live on `AppState` and are not reachable
    /// from a destructor. The host retires them explicitly (`retire_provider_actions`) — the same
    /// lifetime, without wrapping the registry in a `RefCell`.
    pub actions: Vec<crate::actions::ActionHandle>,
}

impl ProviderHandles {
    /// Take ownership of an event subscription so it lives as long as the
    /// provider is mounted.
    pub fn keep(&mut self, sub: ChromeSubscription) {
        self.subscriptions.push(sub);
    }

    /// Take ownership of a registered action's handle, so unmounting retires it.
    pub fn keep_action(&mut self, handle: crate::actions::ActionHandle) {
        self.actions.push(handle);
    }
}

/// The context a component gets while its [`perform`](Provider::perform) runs: **read the store,
/// emit intents** — and nothing else.
///
/// This is that rule written as a type. A provider must not mutate app state directly, so it never sees
/// `&mut AppState`; what it can do instead is ask the store questions and *ask the host* to do
/// things, which the host applies after `perform` returns.
///
/// There is also a borrow reason the design could not avoid: the provider being called lives
/// **inside** `state.chrome_host`, so no `&mut AppState` may be alive while `perform` runs. This
/// holds only an `Rc` alias of the store and a queue, so the borrow ends before the call and the
/// queued intents are applied after it ([`drain`](ProviderCx::drain)).
pub struct ProviderCx<'a> {
    /// The **placement** this call is aimed at — whose cursor and scroll position are the answer.
    mount: &'a str,
    /// An `Rc` alias of the shared chrome store; reads are cheap signal `get`s.
    store: SharedChromeState,
    /// What the component asked the host to do, in order, applied after `perform` returns.
    queued: Vec<crate::chrome::Intent>,
}

impl<'a> ProviderCx<'a> {
    /// Build a context aimed at `mount`, over an alias of the shared store.
    pub fn new(mount: &'a str, store: SharedChromeState) -> Self {
        Self {
            mount,
            store,
            queued: Vec::new(),
        }
    }

    /// The placement this call is aimed at.
    pub fn mount(&self) -> &str {
        self.mount
    }

    /// Read-only state selectors — the same `StateView` a render pass reads through.
    pub fn state(&self) -> StateView<'_> {
        StateView::over(&self.store)
    }

    /// **This placement's** selected row, as the row declared it (`key`).
    ///
    /// Per mount, like the scroll offset and the focus beside it: two placements of one container
    /// have two cursors, so "the selection" is only ever a question about *one* seating. `None`
    /// means nothing is selected, which is the ordinary reason a `perform` declines.
    pub fn selected(&self) -> Option<String> {
        use heca_reactive::SignalGet as _;
        self.store.container_cursor(self.mount).get()
    }

    /// Move **this placement's** cursor to the row that declared `key` (`None` clears it).
    ///
    /// A component owns its own cursor, because only it knows what its rows are and what "next"
    /// means among them — the workspace tree steps workspaces, columns and panes; a label showing
    /// one number has no cursor at all. There is deliberately **no** host-side "step to the next
    /// `key`": that would impose one notion of next on components it means nothing to.
    ///
    /// Writing goes to the **store**, not to app state — read-via-signals / write-via-actions, so
    /// the row outlines follow with no rebuild and the provider still mutates nothing.
    pub fn set_selected(&self, key: Option<String>) {
        self.store.set_container_cursor(self.mount, key);
    }

    /// Ask the host to dispatch an action by name — how a component reaches something it did not
    /// declare (`cx.dispatch("focus_pane", args)`).
    ///
    /// Queued, not run: the host applies it after `perform` returns, when `&mut AppState` is free
    /// again. It goes out through the ordinary intent path, so it is policy-routed and
    /// confirm-gated exactly like the same action from a key or a menu.
    pub fn dispatch(&mut self, action: impl Into<String>, args: crate::chrome::PropMap) {
        self.queued.push(crate::chrome::Intent {
            action: action.into(),
            args,
        });
    }

    /// Queue a fully-built intent. The general form of [`dispatch`](ProviderCx::dispatch).
    pub fn emit(&mut self, intent: crate::chrome::Intent) {
        self.queued.push(intent);
    }

    /// Take what the component asked for, so the host can apply it.
    pub fn drain(&mut self) -> Vec<crate::chrome::Intent> {
        std::mem::take(&mut self.queued)
    }
}

/// The read-only host inputs a container body is projected from. Present only on a
/// context built for a render pass ([`ChromeCtx::for_build`]); a context built to
/// merely observe ([`ChromeCtx::new`]) has none,
/// because there is no frame in flight to read a theme from.
///
/// **Everything here must be true for ANY component**. The frame's theme and the
/// intent sink are: every component paints in the current theme and reports what the user did. A
/// component's *model* is not, and neither is anything derived from one domain — those live on that
/// component's own state, where only it can see them. This used to carry the **workspace tree** and
/// the **program catalog**, so a Docker dock, a notes dock and a label showing one
/// number were each handed a workspaces model through the one context they all share. A new field
/// here has to answer the same question first.
struct RenderInputs<'a> {
    theme: &'a GuiTheme,
    emit: &'a ChromeIntentEmitter,
    /// The action catalog, so a container can ask what an action **looks like**.
    ///
    /// Carried rather than reached for because `ActionMeta.icon` is "the single source of an
    /// action's `Glyph`. Every surface that renders this action reads it from here instead of
    /// inventing its own" (`heca/src/actions.rs`) — and a container that declares a menu over
    /// built-in actions (`close`, `delete_column`, …) has no other way to honour that.
    catalog: &'a crate::actions::ActionCatalog,
    /// The window's move key — what is held to pick up a pane, and a dock.
    move_key: heca_config::theme::ModifierKey,
    /// The keys the user's config gives each action, for a tooltip to show. `None` until the host
    /// says (a test builds without it, and its tooltips carry the label alone).
    shortcuts: Option<&'a crate::chrome::ActionShortcuts>,
}

/// The provider/plugin-facing facade: the read/observe host API, plus the frame's read-only
/// inputs during a render pass.
///
/// Everything reachable here is **read-only**: a provider projects app state into
/// widgets and reports user actions as
/// `InteractionIntent`s through
/// [`emit_intent`](ChromeCtx::emit_intent) — it never mutates app state. The
/// registries a build *does* mutate are the separate, explicit
/// [`BuildCx`](crate::chrome::BuildCx).
pub struct ChromeCtx<'a> {
    app: App,
    /// `Some` during a render pass; `None` for an observe-only context.
    render: Option<RenderInputs<'a>>,
}

impl<'a> ChromeCtx<'a> {
    /// An **observe-only** context over the app's host facade: state selectors and
    /// event subscriptions, no render inputs.
    pub fn new(store: &SharedChromeState) -> Self {
        Self {
            app: App::new(store),
            render: None,
        }
    }

    /// A context for a **render pass**, carrying the frame's read-only inputs so a
    /// container's `build` closure can project them. Built by the chrome render path.
    pub(crate) fn for_build(
        store: &SharedChromeState,
        theme: &'a GuiTheme,
        emit: &'a ChromeIntentEmitter,
        catalog: &'a crate::actions::ActionCatalog,
    ) -> Self {
        Self {
            app: App::new(store),
            render: Some(RenderInputs {
                theme,
                emit,
                catalog,
                move_key: heca_config::theme::ModifierKey::Super,
                shortcuts: None,
            }),
        }
    }

    /// **The keys this window's config gives each action** — what a button's tooltip shows beside
    /// its label. Said once by the host, so a component never captures them and a reload shows the
    /// new ones.
    pub(crate) fn with_shortcuts(mut self, shortcuts: &'a crate::chrome::ActionShortcuts) -> Self {
        if let Some(render) = self.render.as_mut() {
            render.shortcuts = Some(shortcuts);
        }
        self
    }

    /// The window's action keys, or `None` outside a render pass or before the host gave them.
    pub(crate) fn action_shortcuts(&self) -> Option<&crate::chrome::ActionShortcuts> {
        self.render.as_ref().and_then(|r| r.shortcuts)
    }

    /// **The window's move key** for this pass — `settings.interactive_move_modifier`, what is
    /// held to pick up a pane and a dock. Super until said.
    pub(crate) fn with_move_key(mut self, key: heca_config::theme::ModifierKey) -> Self {
        if let Some(render) = self.render.as_mut() {
            render.move_key = key;
        }
        self
    }

    /// The window's move key, or `None` outside a render pass.
    pub(crate) fn move_key(&self) -> Option<heca_config::theme::ModifierKey> {
        self.render.as_ref().map(|r| r.move_key)
    }

    /// **The action catalog** — the one place that owns what an action looks like and what it is
    /// called.
    ///
    /// A container declaring a context menu over an action names the *action*, never a glyph, so
    /// the sidebar's "Close pane" and the command palette's `close` cannot drift apart. It is the
    /// catalog rather than a single lookup because `menu_from_items` — the **one** way a menu is
    /// built, for every surface — takes a catalog, and the host has one too. `None` outside a
    /// render pass.
    pub fn action_catalog(&self) -> Option<&crate::actions::ActionCatalog> {
        self.render.as_ref().map(|r| r.catalog)
    }

    /// The underlying host facade.
    pub fn app(&self) -> &App {
        &self.app
    }

    /// Subscribe by name, by an array of names, or by `"*"`, as in [`crate::MountCx::on`].
    pub fn on<Shape>(
        &self,
        names: impl crate::IntoEventNames<Shape>,
        handler: impl FnMut(&ChromeEvent) + 'static,
    ) -> ChromeSubscription {
        self.app.on(names, handler)
    }

    /// Read-only state selectors (`app.state.*`).
    pub fn state(&self) -> StateView<'_> {
        self.app.state()
    }

    /// The resolved grid-ui [`Theme`](heca_grid_ui::theme::Theme) for this frame, or
    /// `None` outside a render pass. Every color/size a container paints comes from
    /// here — never a literal.
    pub fn theme(&self) -> Option<&GuiTheme> {
        self.render.as_ref().map(|r| r.theme)
    }

    /// The sink a container's widgets report user actions to, or `None` outside a
    /// render pass. Behaviour crosses this boundary as an intent, never as a state
    /// mutation.
    pub fn emit_intent(&self) -> Option<&ChromeIntentEmitter> {
        self.render.as_ref().map(|r| r.emit)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actions::ActionMeta;
    use crate::app::interaction::ActionPolicy;
    use crate::chrome::Intent;
    use heca_grid_ui::Handled;

    /// A dock that declares one action and acts on its own selection — the shape the phase's
    /// worked Docker example has, minus the domain.
    struct Dock {
        id: String,
        /// What `perform` was asked to act on, so the test can see which placement's cursor it read.
        acted_on: std::cell::RefCell<Vec<String>>,
    }

    impl Dock {
        fn new(id: &str) -> Self {
            Self {
                id: id.to_string(),
                acted_on: std::cell::RefCell::new(Vec::new()),
            }
        }
    }

    impl Provider for Dock {
        fn id(&self) -> &str {
            &self.id
        }
        fn kind(&self) -> &str {
            "dock"
        }
        fn title(&self) -> &str {
            "Dock"
        }
        fn supported_regions(&self) -> RegionSet {
            RegionSet::sidebars()
        }
        fn build_contribution(&self, _ctx: &ChromeCtx<'_>) -> Contribution {
            unimplemented!("these tests read the action contract, not the render seam")
        }

        fn actions(&self) -> Vec<ActionMeta> {
            vec![ActionMeta {
                name: "dock.restart_selected".into(),
                label: "Restart".into(),
                description: "Restart the selected thing.".into(),
                category: crate::actions::ActionCategory::Chrome,
                // The host stamps the owner at registration; a component never writes it.
                owner: None,
                icon: None,
                policy: ActionPolicy::Global,
                args: Vec::new(),
                show_in_palette: true,
                confirm: None,
            }]
        }

        fn perform(&self, action: &str, _args: &Intent, cx: &mut ProviderCx<'_>) -> Handled {
            // Nothing selected ⇒ decline. A silent decline is a real answer, not an error.
            let Some(selected) = cx.selected() else {
                return Handled::No;
            };
            match action {
                "dock.restart_selected" => {
                    self.acted_on.borrow_mut().push(selected);
                    // Reaching an action it did NOT declare goes out as a request, never a mutation.
                    cx.dispatch("focus_pane", crate::chrome::PropMap::new());
                    Handled::Yes
                }
                _ => Handled::No,
            }
        }
    }

    /// A container that declares nothing still compiles and behaves — the one-number-widget case,
    /// which is why `actions()` has a default and there is no generic verb set.
    struct Quiet;

    impl Provider for Quiet {
        fn id(&self) -> &str {
            "quiet"
        }
        fn title(&self) -> &str {
            "Quiet"
        }
        fn supported_regions(&self) -> RegionSet {
            RegionSet::sidebars()
        }
        /// A body built from **nothing but the shared context** — one label, no model, no catalog.
        fn build_contribution(&self, _ctx: &ChromeCtx<'_>) -> Contribution {
            Contribution::Container(crate::chrome::ContainerContribution::new(
                self,
                |ctx: &ChromeCtx<'_>, _bx: &mut crate::chrome::BuildCx<'_>| {
                    // The theme is there for anyone; nothing else is needed to render a number.
                    let _theme = ctx
                        .theme()
                        .expect("a render pass carries the frame's theme");
                    heca_grid_ui::widgets::Label::new("42")
                },
            ))
        }
    }

    fn store() -> SharedChromeState {
        SharedChromeState::new(
            heca_grid_ui::Length::Px(240.0),
            heca_grid_ui::Length::Px(240.0),
        )
    }

    #[test]
    fn a_component_that_declares_nothing_is_a_real_answer() {
        let quiet = Quiet;
        assert!(quiet.actions().is_empty());
        assert_eq!(
            quiet.kind(),
            "quiet",
            "kind defaults to id, so a single-placement container needs no ceremony",
        );
        let s = store();
        let mut cx = ProviderCx::new("quiet", s);
        assert_eq!(
            quiet.perform("anything", &Intent::new("anything"), &mut cx),
            Handled::No,
        );
    }

    /// **A component that knows nothing about panes builds with the same context**.
    ///
    /// `ChromeCtx::for_build` used to carry the workspace tree and the program catalog, so this
    /// dock — which shows one number — was handed another component's model through the contract
    /// they share. The context now carries only the frame's theme and the intent sink; a component's
    /// own model lives on its own state, where only it can see it.
    #[test]
    fn the_shared_context_carries_nothing_of_one_components_domain() {
        let store = store();
        let theme = heca_grid_ui::theme::Theme::default();
        let emit: crate::chrome::ChromeIntentEmitter = crate::chrome::ChromeIntentEmitter::of(
            crate::app::interaction::InteractionSource::Keyboard,
            |_, _| {},
        );
        let catalog = crate::actions::ActionCatalog::with_builtins();
        let ctx = ChromeCtx::for_build(&store, &theme, &emit, &catalog);

        let Contribution::Container(c) = Quiet.build_contribution(&ctx) else {
            panic!("the quiet dock contributes a container");
        };
        let mut signals = crate::chrome::ChromeSignals::default();
        let mut drag = crate::chrome::DragItemRegistry::default();
        let mut bx = crate::chrome::BuildCx::new("quiet", &mut signals, &mut drag);
        let body = (c.build)(&ctx, &mut bx);

        assert!(body.base().children.is_empty(), "one label, no rows");
        assert!(
            drag.items().is_empty(),
            "…and it registered nothing host-side"
        );
        assert!(
            heca_grid_ui::collect_hints(body.as_ref()).is_empty(),
            "…and declared no hint"
        );
    }

    #[test]
    fn kind_is_the_type_and_id_is_the_placement() {
        let a = Dock::new("dock.left");
        let b = Dock::new("dock.right");
        assert_eq!(a.kind(), b.kind(), "two placements are one type");
        assert_ne!(a.id(), b.id(), "…and two seatings");
    }

    /// `perform` reads **this placement's** cursor, so the same component seated twice acts on two
    /// different rows.
    #[test]
    fn perform_acts_on_the_cursor_of_the_mount_it_was_aimed_at() {
        let s = store();
        s.set_container_cursor("dock.left", Some("alpha".into()));
        s.set_container_cursor("dock.right", Some("beta".into()));
        let dock = Dock::new("dock.left");
        let intent = Intent::new("dock.restart_selected");

        let mut left = ProviderCx::new("dock.left", s.clone());
        assert_eq!(
            dock.perform("dock.restart_selected", &intent, &mut left),
            Handled::Yes,
        );
        let mut right = ProviderCx::new("dock.right", s.clone());
        assert_eq!(
            dock.perform("dock.restart_selected", &intent, &mut right),
            Handled::Yes,
        );

        assert_eq!(
            dock.acted_on.borrow().as_slice(),
            ["alpha", "beta"],
            "one component, two placements, two selections",
        );
    }

    /// A component moves its **own** cursor, and only its own — the placement it was called on.
    #[test]
    fn a_component_moves_its_own_cursor() {
        let s = store();
        let cx = ProviderCx::new("dock.left", s.clone());
        cx.set_selected(Some("row-2".into()));

        assert_eq!(cx.selected(), Some("row-2".to_string()));
        assert_eq!(
            ProviderCx::new("dock.right", s).selected(),
            None,
            "the other placement of the same component is untouched",
        );
    }

    #[test]
    fn nothing_selected_is_a_silent_decline() {
        let s = store();
        let dock = Dock::new("dock.left");
        let mut cx = ProviderCx::new("dock.left", s);
        assert_eq!(
            dock.perform(
                "dock.restart_selected",
                &Intent::new("dock.restart_selected"),
                &mut cx
            ),
            Handled::No,
        );
        assert!(dock.acted_on.borrow().is_empty());
        assert!(cx.drain().is_empty(), "a decline asks the host for nothing");
    }

    /// What a component asks for is **queued**, not run: the host applies it after `perform`
    /// returns, when `&mut AppState` is free again — which is also what keeps the request on the
    /// policy-routed path instead of past it.
    #[test]
    fn what_a_component_asks_for_is_queued_for_the_host() {
        let s = store();
        s.set_container_cursor("dock.left", Some("alpha".into()));
        let dock = Dock::new("dock.left");
        let mut cx = ProviderCx::new("dock.left", s);
        dock.perform(
            "dock.restart_selected",
            &Intent::new("dock.restart_selected"),
            &mut cx,
        );

        let queued = cx.drain();
        assert_eq!(queued.len(), 1);
        assert_eq!(queued[0].action, "focus_pane");
        assert!(cx.drain().is_empty(), "draining takes them");
    }

    /// An unknown id declines rather than panicking — a component is asked about ids it may not own
    /// (a remount, a stale binding).
    #[test]
    fn an_unknown_action_id_declines() {
        let s = store();
        s.set_container_cursor("dock.left", Some("alpha".into()));
        let dock = Dock::new("dock.left");
        let mut cx = ProviderCx::new("dock.left", s);
        assert_eq!(
            dock.perform("someone.elses.action", &Intent::new("x"), &mut cx),
            Handled::No,
        );
    }
}
