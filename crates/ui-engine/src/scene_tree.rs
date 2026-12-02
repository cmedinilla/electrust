//! The retained scene tree and the application of UI command batches.

use std::collections::HashMap;

use core_protocol::{NodeId, NodeKind, Props, ROOT_NODE_ID, UiCommand};
use taffy::prelude::*;

use crate::EngineError;
use crate::layout::{LayoutRect, Viewport, to_taffy};
use crate::text::{DEFAULT_FONT_SIZE, TextContext, measure};

/// A host node, as created by the React renderer.
#[derive(Debug, Clone)]
pub struct Node {
    pub id: NodeId,
    pub kind: NodeKind,
    pub props: Props,
    pub parent: Option<NodeId>,
    pub children: Vec<NodeId>,
    /// Only for [`NodeKind::RawText`].
    pub text: Option<String>,
    layout_id: taffy::NodeId,
}

/// Retained scene tree + mirrored Taffy tree + cached absolute layout.
pub struct SceneTree {
    nodes: HashMap<NodeId, Node>,
    taffy: TaffyTree<TextContext>,
    rects: HashMap<NodeId, LayoutRect>,
    last_viewport: Option<Viewport>,
    layout_dirty: bool,
    /// Incremented on every change that requires a repaint.
    generation: u64,
}

impl Default for SceneTree {
    fn default() -> Self {
        Self::new()
    }
}

impl SceneTree {
    pub fn new() -> Self {
        let mut taffy = TaffyTree::new();
        let layout_id = taffy
            .new_leaf(to_taffy(NodeKind::Box, &Default::default()))
            .expect("creating the root taffy node cannot fail");
        let root = Node {
            id: ROOT_NODE_ID,
            kind: NodeKind::Box,
            props: Props::default(),
            parent: None,
            children: Vec::new(),
            text: None,
            layout_id,
        };
        Self {
            nodes: HashMap::from([(ROOT_NODE_ID, root)]),
            taffy,
            rects: HashMap::new(),
            last_viewport: None,
            layout_dirty: true,
            generation: 0,
        }
    }

    pub fn node(&self, id: NodeId) -> Option<&Node> {
        self.nodes.get(&id)
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.len() <= 1
    }

    /// Monotonic counter bumped on every visual change; compare to decide redraws.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn layout_rect(&self, id: NodeId) -> Option<LayoutRect> {
        self.rects.get(&id).copied()
    }

    /// Applies a whole React commit. Invalid commands are skipped (and reported) so a
    /// single bad mutation cannot take the whole UI down.
    pub fn apply_batch(&mut self, batch: &[UiCommand]) -> Vec<EngineError> {
        let errors: Vec<EngineError> = batch
            .iter()
            .filter_map(|cmd| self.apply(cmd).err())
            .collect();
        if !batch.is_empty() {
            self.layout_dirty = true;
            self.generation += 1;
        }
        for e in &errors {
            tracing::warn!("ui batch: {e}");
        }
        errors
    }

    pub fn apply(&mut self, cmd: &UiCommand) -> Result<(), EngineError> {
        match cmd {
            UiCommand::CreateNode { id, kind, props } => self.create(*id, *kind, props.clone()),
            UiCommand::UpdateProps { id, props } => {
                let node = self
                    .nodes
                    .get_mut(id)
                    .ok_or(EngineError::UnknownNode(*id))?;
                node.props = props.clone();
                self.taffy
                    .set_style(node.layout_id, to_taffy(node.kind, &node.props.style))?;
                Ok(())
            }
            UiCommand::AppendChild { parent, child } => self.insert(*parent, *child, None),
            UiCommand::InsertBefore {
                parent,
                child,
                before,
            } => self.insert(*parent, *child, Some(*before)),
            UiCommand::RemoveChild { parent, child } => {
                self.detach(*parent, *child)?;
                self.destroy_subtree(*child);
                Ok(())
            }
            UiCommand::SetText { id, text } => {
                let node = self
                    .nodes
                    .get_mut(id)
                    .ok_or(EngineError::UnknownNode(*id))?;
                if node.kind != NodeKind::RawText {
                    return Err(EngineError::NotText(*id));
                }
                node.text = Some(text.clone());
                let layout_id = node.layout_id;
                let font_size = self.inherited_font_size(*id);
                self.taffy.set_node_context(
                    layout_id,
                    Some(TextContext {
                        text: text.clone(),
                        font_size,
                    }),
                )?;
                Ok(())
            }
        }
    }

    fn create(&mut self, id: NodeId, kind: NodeKind, props: Props) -> Result<(), EngineError> {
        if self.nodes.contains_key(&id) {
            return Err(EngineError::DuplicateNode(id));
        }
        let style = to_taffy(kind, &props.style);
        let layout_id = match kind {
            NodeKind::RawText => self
                .taffy
                .new_leaf_with_context(style, TextContext::default())?,
            NodeKind::Box | NodeKind::Text => self.taffy.new_leaf(style)?,
        };
        self.nodes.insert(
            id,
            Node {
                id,
                kind,
                props,
                parent: None,
                children: Vec::new(),
                text: None,
                layout_id,
            },
        );
        Ok(())
    }

    fn insert(
        &mut self,
        parent: NodeId,
        child: NodeId,
        before: Option<NodeId>,
    ) -> Result<(), EngineError> {
        if child == ROOT_NODE_ID {
            return Err(EngineError::RootMutation("re-parented"));
        }
        if !self.nodes.contains_key(&parent) {
            return Err(EngineError::UnknownNode(parent));
        }
        // React may "move" an already attached node: detach it first.
        if let Some(old_parent) = self
            .nodes
            .get(&child)
            .ok_or(EngineError::UnknownNode(child))?
            .parent
        {
            self.detach(old_parent, child)?;
        }
        let parent_node = self.nodes.get_mut(&parent).expect("checked above");
        let index = match before {
            Some(b) => parent_node
                .children
                .iter()
                .position(|c| *c == b)
                .ok_or(EngineError::NotAChild { parent, child: b })?,
            None => parent_node.children.len(),
        };
        parent_node.children.insert(index, child);
        let parent_layout = parent_node.layout_id;
        let child_node = self.nodes.get_mut(&child).expect("checked above");
        child_node.parent = Some(parent);
        self.taffy
            .insert_child_at_index(parent_layout, index, child_node.layout_id)?;
        Ok(())
    }

    fn detach(&mut self, parent: NodeId, child: NodeId) -> Result<(), EngineError> {
        let parent_node = self
            .nodes
            .get_mut(&parent)
            .ok_or(EngineError::UnknownNode(parent))?;
        let index = parent_node
            .children
            .iter()
            .position(|c| *c == child)
            .ok_or(EngineError::NotAChild { parent, child })?;
        parent_node.children.remove(index);
        let parent_layout = parent_node.layout_id;
        let child_node = self
            .nodes
            .get_mut(&child)
            .ok_or(EngineError::UnknownNode(child))?;
        child_node.parent = None;
        self.taffy
            .remove_child(parent_layout, child_node.layout_id)?;
        Ok(())
    }

    fn destroy_subtree(&mut self, id: NodeId) {
        let mut stack = vec![id];
        while let Some(current) = stack.pop() {
            if let Some(node) = self.nodes.remove(&current) {
                stack.extend(node.children.iter().copied());
                let _ = self.taffy.remove(node.layout_id);
                self.rects.remove(&current);
            }
        }
    }

    fn inherited_font_size(&self, id: NodeId) -> f32 {
        let mut current = Some(id);
        while let Some(cid) = current {
            let node = &self.nodes[&cid];
            if let Some(fs) = node.props.style.font_size {
                return fs;
            }
            current = node.parent;
        }
        DEFAULT_FONT_SIZE
    }

    /// Recomputes layout if the tree or the viewport changed. Returns `true` if layout ran.
    pub fn compute_layout(&mut self, viewport: Viewport) -> Result<bool, EngineError> {
        if !self.layout_dirty && self.last_viewport == Some(viewport) {
            return Ok(false);
        }

        // Font size is inherited, so it can only be resolved once the node is attached.
        let text_nodes: Vec<(taffy::NodeId, f32)> = self
            .nodes
            .values()
            .filter(|n| n.kind == NodeKind::RawText)
            .map(|n| (n.layout_id, self.inherited_font_size(n.id)))
            .collect();
        for (layout_id, font_size) in text_nodes {
            let needs_update = self
                .taffy
                .get_node_context_mut(layout_id)
                .is_some_and(|ctx| ctx.font_size != font_size);
            if needs_update {
                let ctx = self.taffy.get_node_context_mut(layout_id).expect("checked");
                ctx.font_size = font_size;
                self.taffy.mark_dirty(layout_id)?;
            }
        }

        let root = &self.nodes[&ROOT_NODE_ID];
        let mut root_style = to_taffy(root.kind, &root.props.style);
        root_style.size = Size {
            width: Dimension::length(viewport.width),
            height: Dimension::length(viewport.height),
        };
        let root_layout = root.layout_id;
        self.taffy.set_style(root_layout, root_style)?;

        self.taffy.compute_layout_with_measure(
            root_layout,
            Size {
                width: AvailableSpace::Definite(viewport.width),
                height: AvailableSpace::Definite(viewport.height),
            },
            |inputs, _node, ctx, style| {
                taffy::compute_leaf_layout(
                    inputs,
                    style,
                    |_, _| 0.0,
                    |known, available| {
                        let Some(ctx) = ctx else { return Size::ZERO };
                        let max_width = known.width.or(match available.width {
                            AvailableSpace::Definite(w) => Some(w),
                            _ => None,
                        });
                        let (w, h) = measure(ctx, max_width);
                        Size {
                            width: known.width.unwrap_or(w),
                            height: known.height.unwrap_or(h),
                        }
                    },
                )
            },
        )?;

        self.collect_rects();
        self.layout_dirty = false;
        self.last_viewport = Some(viewport);
        self.generation += 1;
        Ok(true)
    }

    /// Converts Taffy's parent-relative layouts into absolute window-space rects.
    fn collect_rects(&mut self) {
        self.rects.clear();
        let mut stack = vec![(ROOT_NODE_ID, 0.0f32, 0.0f32)];
        while let Some((id, ox, oy)) = stack.pop() {
            let node = &self.nodes[&id];
            let Ok(layout) = self.taffy.layout(node.layout_id) else {
                continue;
            };
            let rect = LayoutRect {
                x: ox + layout.location.x,
                y: oy + layout.location.y,
                width: layout.size.width,
                height: layout.size.height,
            };
            self.rects.insert(id, rect);
            stack.extend(node.children.iter().map(|c| (*c, rect.x, rect.y)));
        }
    }

    /// Depth-first walk in paint order (parent before children, siblings in order).
    pub fn walk(&self, mut visit: impl FnMut(&Node, usize)) {
        let mut stack = vec![(ROOT_NODE_ID, 0usize)];
        while let Some((id, depth)) = stack.pop() {
            let Some(node) = self.nodes.get(&id) else {
                continue;
            };
            visit(node, depth);
            stack.extend(node.children.iter().rev().map(|c| (*c, depth + 1)));
        }
    }

    /// Human-readable dump of the attached tree, for debugging (`ELECTRUST_DUMP_TREE=1`).
    pub fn debug_dump(&self) -> String {
        let mut out = String::new();
        self.walk(|node, depth| {
            let rect = self.layout_rect(node.id).unwrap_or_default();
            let label = match (&node.kind, &node.text) {
                (NodeKind::RawText, Some(t)) => format!("{t:?}"),
                (kind, _) => format!("<{kind:?}>").to_lowercase(),
            };
            out.push_str(&format!(
                "{:indent$}#{} {label} @ ({:.0},{:.0}) {:.0}x{:.0}\n",
                "",
                node.id,
                rect.x,
                rect.y,
                rect.width,
                rect.height,
                indent = depth * 2
            ));
        });
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core_protocol::{EventKind, UiBatch};

    fn batch(json: &str) -> UiBatch {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn builds_tree_lays_out_and_hit_tests() {
        let mut tree = SceneTree::new();
        let errors = tree.apply_batch(&batch(
            r#"[
            {"op":"createNode","id":1,"kind":"box","props":{"style":{"padding":10,"flexDirection":"row","gap":5}}},
            {"op":"createNode","id":2,"kind":"box","props":{"style":{"width":50,"height":20},"listeners":["click"]}},
            {"op":"createNode","id":3,"kind":"text"},
            {"op":"createNode","id":4,"kind":"rawText"},
            {"op":"setText","id":4,"text":"Count: 1"},
            {"op":"appendChild","parent":3,"child":4},
            {"op":"appendChild","parent":1,"child":2},
            {"op":"appendChild","parent":1,"child":3},
            {"op":"appendChild","parent":0,"child":1}
        ]"#,
        ));
        assert!(errors.is_empty(), "{errors:?}");
        assert!(
            tree.compute_layout(Viewport {
                width: 400.0,
                height: 300.0
            })
            .unwrap()
        );

        let button = tree.layout_rect(2).unwrap();
        assert_eq!(
            (button.x, button.y, button.width, button.height),
            (10.0, 10.0, 50.0, 20.0)
        );
        let text = tree.layout_rect(4).unwrap();
        assert!(text.width > 0.0 && text.x >= 65.0, "{text:?}");

        assert_eq!(tree.hit_test(20.0, 15.0, EventKind::Click), Some(2));
        assert_eq!(tree.hit_test(300.0, 200.0, EventKind::Click), None);

        // Re-layout is skipped when nothing changed.
        assert!(
            !tree
                .compute_layout(Viewport {
                    width: 400.0,
                    height: 300.0
                })
                .unwrap()
        );

        tree.apply_batch(&batch(r#"[{"op":"removeChild","parent":1,"child":3}]"#));
        assert!(tree.node(3).is_none() && tree.node(4).is_none());
        assert_eq!(tree.len(), 3);
    }

    #[test]
    fn insert_before_and_move() {
        let mut tree = SceneTree::new();
        tree.apply_batch(&batch(
            r#"[
            {"op":"createNode","id":1,"kind":"box"},
            {"op":"createNode","id":2,"kind":"box"},
            {"op":"appendChild","parent":0,"child":1},
            {"op":"insertBefore","parent":0,"child":2,"before":1},
            {"op":"appendChild","parent":0,"child":2}
        ]"#,
        ));
        assert_eq!(tree.node(ROOT_NODE_ID).unwrap().children, vec![1, 2]);
    }

    #[test]
    fn reports_invalid_commands_without_aborting() {
        let mut tree = SceneTree::new();
        let errors = tree.apply_batch(&batch(
            r#"[
            {"op":"appendChild","parent":0,"child":99},
            {"op":"createNode","id":1,"kind":"box"},
            {"op":"appendChild","parent":0,"child":1}
        ]"#,
        ));
        assert_eq!(errors.len(), 1);
        assert_eq!(tree.node(ROOT_NODE_ID).unwrap().children, vec![1]);
    }
}
