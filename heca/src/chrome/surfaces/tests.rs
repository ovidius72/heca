//! A surface placed in the window participates in the window's normal paint pass.

use crate::chrome::*;
use heca_grid_ui::scene::{DrawCommand, HostDraw};
use heca_grid_ui::widgets::{Flex, Overlay};

/// Every `HostDraw::Backdrop` radius the scene recorded, in order.
fn backdrops(scene: &Scene) -> Vec<f32> {
    scene
        .iter()
        .filter_map(|c| match c {
            DrawCommand::Host(h) => match h.draw {
                HostDraw::Backdrop { radius, .. } => Some(radius),
                HostDraw::Surface { .. } | HostDraw::Image { .. } => None,
            },
            _ => None,
        })
        .collect()
}

/// Place a surface in a window root and paint the root, exactly as a frame does.
fn painted(frosted: bool) -> Vec<f32> {
    let theme = GuiTheme::default();
    let mut root = new_window_root();
    let surface = Overlay::new()
        .blur(frosted)
        .panel(Flex::row())
        .default_open(true);
    place_surface(
        &mut root,
        "surface:1",
        heca_grid_ui::WidgetModel::new(surface),
    );
    let scene = paint_chrome_root(&mut root, 1000.0, 800.0, &theme);
    backdrops(&scene)
}

/// **The frost travels with the surface, and one walk paints it.**
///
/// Nothing here reaches for a registry: the surface is a child of the window root, the root's
/// own paint walks it, and the blur it asked for comes out in the scene. That is the whole
/// rule in one assertion — there is no second pass over a parallel list of trees.
#[test]
fn a_frosted_surface_placed_in_the_tree_asks_for_its_blur() {
    assert_eq!(
        painted(true),
        vec![GuiTheme::default().colors.overlay_frost_radius]
    );
}

/// **A surface that did not ask summons no blur pass.**
#[test]
fn a_plain_surface_records_no_backdrop() {
    assert!(painted(false).is_empty());
}
