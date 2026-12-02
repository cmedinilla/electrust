//! Spatial queries over the computed layout.

use core_protocol::{EventKind, NodeId, ROOT_NODE_ID};

use crate::SceneTree;

impl SceneTree {
    /// Returns the path from the root to the deepest node containing `(x, y)`,
    /// in paint order (last = topmost). Empty if the point is outside the window.
    pub fn hit_path(&self, x: f32, y: f32) -> Vec<NodeId> {
        let mut path = Vec::new();
        let mut current = ROOT_NODE_ID;
        while let Some(rect) = self.layout_rect(current) {
            if !rect.contains(x, y) {
                break;
            }
            path.push(current);
            // Later siblings paint on top, so search children back-to-front.
            let next = self.node(current).and_then(|n| {
                n.children
                    .iter()
                    .rev()
                    .copied()
                    .find(|c| self.layout_rect(*c).is_some_and(|r| r.contains(x, y)))
            });
            match next {
                Some(child) => current = child,
                None => break,
            }
        }
        path
    }

    /// The deepest node under `(x, y)` that listens to `kind` (DOM-like bubbling target
    /// resolution: walk the hit path upwards until a listener is found).
    pub fn hit_test(&self, x: f32, y: f32, kind: EventKind) -> Option<NodeId> {
        self.hit_path(x, y).into_iter().rev().find(|id| {
            self.node(*id)
                .is_some_and(|n| n.props.listeners.contains(&kind))
        })
    }
}
