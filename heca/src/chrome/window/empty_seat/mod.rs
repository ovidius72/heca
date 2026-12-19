//! **A seat in the window root that nothing is in yet** — where the workspace or the chrome goes.

use heca_grid_ui::builders::IdentityExt as _;
use heca_grid_ui::widgets::Flex;

/// A seat nothing is in yet: an empty box, named, taking no room.
pub(crate) fn empty_seat(name: &str) -> Flex {
    Flex::column().key(name)
}
