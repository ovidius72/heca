//! App-level orchestration modules.
//!
//! These modules keep runtime wiring concerns out of `main.rs` while preserving
//! the current behavior and ownership boundaries.

pub mod backend_factory;
pub mod backend_store;
pub(crate) mod cli;
pub(crate) mod conflicts;
pub(crate) mod context_menu;
pub(crate) mod drop_point;
pub mod events;
pub(crate) mod expose;
pub mod focus;
pub(crate) mod frame;
pub(crate) mod frame_reasons;
pub(crate) mod frame_times;
pub mod git_monitor;
pub mod input;
pub(crate) mod install_command;
pub mod interaction;
pub mod keyboard;
pub(crate) mod keys_show;
pub mod lifecycle;
pub mod mutations;
pub(crate) mod named_layers;
pub(crate) mod overlays;
pub mod places;
pub mod process_monitor;
pub mod registry;
pub mod render;
pub(crate) mod scene_flush;
pub mod selection;
pub mod startup;
pub(crate) mod startup_notice;
pub mod terminal_host;
pub mod terminal_metrics;
pub mod terminal_process;
pub mod terminal_render;
pub(crate) mod terminal_zoom;
pub(crate) mod tree_focus;
pub(crate) mod tree_keys;
mod window_loop;
