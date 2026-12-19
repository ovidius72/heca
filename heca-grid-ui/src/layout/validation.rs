//! Validate retained layout links before handing the tree to taffy.

use super::*;

impl LayoutEngine {
    /// **Every node the engine will walk is live** — checked once the pass has removed what it no
    /// longer holds, before the engine walks the tree. The walk is the engine's own: from the root,
    /// through each node's children and through the positioned boxes it keeps as their containing
    /// block (taffy's hoisted list). That list is refreshed only when the engine lays its block out
    /// again as a container, so it may still name a removed box on a block about to be, and must
    /// not on one that will not be: a block out of the layout (`display: none`, itself or above), a
    /// block with no children left, or one the engine answers from its cache. A removed node
    /// reached there would make the engine read a slot that is gone and stop the window. Said
    /// through `defect`, naming the node that lists it, and the pass fails instead: the frame keeps
    /// its last layout and the next one starts the tree afresh.
    pub(super) fn every_child_is_live(
        &self,
        root: &dyn Component,
        top: taffy::NodeId,
    ) -> Result<(), taffy::TaffyError> {
        let out_of_layout = |node| {
            self.tree
                .style(node)
                .is_ok_and(|s| s.display == taffy::Display::None)
        };
        let mut walked = HashSet::new();
        let mut to_walk = vec![(top, out_of_layout(top))];
        let mut dangling = None;
        while let Some((node, unlaid)) = to_walk.pop() {
            if !walked.insert(node) {
                continue;
            }
            let relaid = !unlaid
                && self.tree.child_count(node) > 0
                && self.tree.dirty(node).unwrap_or(false);
            let listed = [
                (self.tree.children(node).unwrap_or_default(), "child", true),
                (
                    self.tree
                        .hoisted_children(node)
                        .map(<[_]>::to_vec)
                        .unwrap_or_default(),
                    "positioned box it is the containing block of",
                    !relaid,
                ),
            ];
            for (nodes, as_what, walked_as_it_is) in listed {
                for child in nodes {
                    if self.live.contains(&child) {
                        to_walk.push((child, unlaid || out_of_layout(child)));
                    } else if walked_as_it_is && dangling.is_none() {
                        dangling = Some((node, child, as_what));
                    }
                }
            }
        }
        let Some((parent, child, as_what)) = dangling else {
            return Ok(());
        };
        let named = |node| {
            path_to_node(root, node, &mut Vec::new()).map_or_else(
                || "no widget".to_owned(),
                |path| {
                    crate::component::node_at(root, &path)
                        .map_or_else(String::new, |widget| reported_name(widget, &path))
                },
            )
        };
        crate::defect(format_args!(
            "the layout of {} still lists, as a {as_what}, a node the pass removed ({child:?}, \
             held by {}); the pass is skipped and the next one starts the tree afresh",
            named(parent),
            named(child),
        ));
        Err(taffy::TaffyError::InvalidChildNode(child))
    }
}

/// The path from `c` to the widget laid out as `node`, if one is.
fn path_to_node(
    c: &dyn Component,
    node: taffy::NodeId,
    path: &mut Vec<usize>,
) -> Option<Vec<usize>> {
    if c.base().node == Some(node) {
        return Some(path.clone());
    }
    for (i, child) in c.base().children.iter().enumerate() {
        path.push(i);
        if let Some(found) = path_to_node(child.as_ref(), node, path) {
            return Some(found);
        }
        path.pop();
    }
    None
}
