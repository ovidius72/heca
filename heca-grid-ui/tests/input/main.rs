use heca_reactive::{SignalGet as _, SignalUpdate as _, signal};
#[path = "../common/mod.rs"]
mod common;

use common::{click_at, give_keyboard, type_text};
use heca_grid_ui::FrameWalk as _;
use heca_grid_ui::prelude::*;
use heca_grid_ui::{DrawCommand, Event, LayoutEngine, Point, Size, Theme};

mod binding;
mod editing;
mod presentation;
mod selection;
