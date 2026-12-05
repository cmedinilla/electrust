//! Spatial queries over the computed layout.

use core_protocol::{EventKind, NodeId, ROOT_NODE_ID};

use crate::SceneTree;
use crate::layout::{LayoutRect, clips_content};

impl SceneTree {
    /// Returns the path from the root to the topmost node containing `(x, y)`, where
    /// "topmost" follows paint order (see [`SceneTree::children_in_paint_order`]). A node
    /// can be hit outside its parent's rect (an absolute badge, an overflowing child)
    /// unless an ancestor clips its content and the point is outside that clip. Empty if
    /// the point is outside the window.
    pub fn hit_path(&self, x: f32, y: f32) -> Vec<NodeId> {
        let mut path = Vec::new();
        if self
            .layout_rect(ROOT_NODE_ID)
            .is_some_and(|root| root.contains(x, y))
        {
            self.hit(ROOT_NODE_ID, x, y, None, &mut path);
            path.reverse();
        }
        path
    }

    /// Depth-first search in reverse paint order. On a hit, pushes the path from the hit
    /// node up to `id` (deepest first) and returns `true`. `clip` is the intersection of
    /// the padding boxes of the clipping ancestors.
    fn hit(
        &self,
        id: NodeId,
        x: f32,
        y: f32,
        clip: Option<LayoutRect>,
        path: &mut Vec<NodeId>,
    ) -> bool {
        // Inline and hidden nodes have no rect, and neither do their subtrees.
        let (Some(rect), Some(node)) = (self.layout_rect(id), self.node(id)) else {
            return false;
        };
        // Clips nest, so nothing below a clip the point is outside of can be hit.
        if clip.is_some_and(|c| !c.contains(x, y)) {
            return false;
        }
        let style = &node.props.style;
        let child_clip = if clips_content(style) {
            let border = style.border_width.filter(|w| *w > 0.0).unwrap_or(0.0);
            let padding_box = LayoutRect {
                x: rect.x + border,
                y: rect.y + border,
                width: (rect.width - 2.0 * border).max(0.0),
                height: (rect.height - 2.0 * border).max(0.0),
            };
            Some(clip.map_or(padding_box, |c| c.intersection(&padding_box)))
        } else {
            clip
        };
        // Paragraph roots are leaves here: their inline children have no rects.
        let topmost_child = self
            .children_in_paint_order(id)
            .iter()
            .rev()
            .any(|child| self.hit(*child, x, y, child_clip, path));
        if topmost_child || rect.contains(x, y) {
            path.push(id);
            return true;
        }
        false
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
