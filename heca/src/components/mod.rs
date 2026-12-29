//! **App-level components** — compositions of `heca-grid-ui` widgets that bind an app concept.
//!
//! The bricks are shared and the walls were not: every composed shape — a dock row, a pane header,
//! an action button, a card in the map — lived inside the one function that needed it, so the only
//! way for a second surface or a plugin to have the same row was to read that file and copy it.
//! This module is where a shape goes once it is wanted by name.
//!
//! # What belongs here, and what does not
//!
//! | | where it lives |
//! |---|---|
//! | Generic, self-contained, complete on its own — `Row`, `ScrollRegion`, `Dialog` | **`heca-grid-ui`.** If it can be built inside the library, it belongs in the library — the test is capability, not size. |
//! | A composition that **also binds an app concept** — an `Intent`, an action **name**, a drag id, a chrome signal, a `key` | **a component.** That binding is the *only* thing that justifies leaving the library. |
//! | A composition that binds **none** of them | a widget in the wrong crate. Send it down; do not keep it up here. |
//!
//! # Where a component lives — beside its surface first
//!
//! A component is born **next to the surface that uses it**, in its own folder:
//!
//! ```text
//! heca/src/chrome/<group>/<surface>/
//! ├── mod.rs      host wiring (the part that needs `AppState`)
//! ├── model.rs    the surface's data, reduced from the session
//! └── <thing>_row/mod.rs   the row's properties and `View::render`
//! ```
//!
//! It moves **here** the day a **second** surface wants it — DRY applied when the duplication is
//! real, not when it is predicted. Until something is shared, a global folder only puts distance
//! between a component and its only caller. **The second caller is the move**, and it is a move,
//! never a copy: two paths over one shape cannot stay identical, and nothing fails when they drift.
//!
//! # How to write one
//!
//! [`FolderLine`] is a native example. `#[heca_grid_ui::view]` generates its constructor from
//! the required properties and builders for optional ones. Its `render(&self) -> impl Component`
//! hands the live path to the label instead of reading it once. The caller imports the type and
//! places it with `.child(FolderLine::new(path))`; the window mounts it.
//!
//! - **Pass values and intents**, not `AppState` or a build context. If the component subscribes
//!   to a host event, it returns the subscription from its own `on_mount`, not a child's listener.
//! - **Name the action, never the styling.** The icon comes from `ActionCatalog::icon`, the
//!   shortcut from `ActionShortcuts`, the tooltip from `action_tooltip`, every colour and size
//!   from the `Theme`. A component that spells a shortcut or picks a glyph has taken over a job
//!   that has one owner.
//! - **Sizes are shares, never computed pixels.** The moment a composition multiplies model
//!   numbers by a scale of its own it has taken over the layout engine's job — and then it owns
//!   *every* term: the window, the overlay margin, the panel padding, the gaps, the row count,
//!   each row's height, the scroll centring. Miss one and everything is wrong by exactly that
//!   term. The exposé did this and took **seven attempts, six of them wrong, each missing a
//!   different term**. Express it as `Length::Percent` of a shared denominator and `grow` weights and
//!   taffy answers it exactly, at every window size. (`grow` alone always *fills* its container —
//!   that is what flex-grow means — so "a share of the widest sibling" is a percentage, not a
//!   grow weight.)
//!
//! # The test rule — one headless test per component
//!
//! Headless, asserting the built tree or the painted scene, **never a flag**. This is what "never
//! `&AppState`" exists *for*: a component that cannot be constructed without a window cannot be
//! checked without the maintainer opening the app and photographing it, which is exactly how the
//! exposé came to be debugged by eye against a green suite.
//!
//! Two patterns to follow:
//!
//! - `folder_line/tests.rs` changes a live path and checks what the line actually draws.
//! - `heca-grid-ui/tests/intrinsic_lifecycle.rs` changes a view's properties and checks that
//!   its child updates without releasing or reacquiring the view's subscription.
//!
//! A component whose size is a share gets the test that share exists for: **lay it out in a box and
//! assert it never exceeds it**, at several sizes and child counts.

pub(crate) mod folder_line;
#[cfg(test)]
pub(crate) mod testing;

pub use folder_line::{FolderLine, FolderLineProps};
