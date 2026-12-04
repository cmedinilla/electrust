//! The retained scene tree and the application of UI command batches.
//!
//! Text model: a `text` node whose parent is not a `text` (and a `rawText` with no
//! `text` parent) is a *paragraph root*: one Taffy leaf measured by the text engine.
//! Everything below a `text` is *inline*: it stays in the scene tree but never becomes
//! a Taffy child, so it has no layout rect of its own.

use std::collections::{HashMap, HashSet};

use core_protocol::{NodeId, NodeKind, Props, ROOT_NODE_ID, Style, TextAlign, UiCommand};
use taffy::prelude::*;

use crate::EngineError;
use crate::layout::{LayoutRect, Viewport, to_taffy};
use crate::text::{
    DEFAULT_FONT_FAMILY, DEFAULT_FONT_SIZE, DEFAULT_FONT_WEIGHT, FontSource, Paragraph,
    ParagraphSource, SpanStyle, TextEngine,
};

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
    /// Leaf context = the paragraph root the leaf measures (for `text`/`rawText`).
    taffy: TaffyTree<NodeId>,
    rects: HashMap<NodeId, LayoutRect>,
    /// Content boxes (inside padding and border) of laid-out paragraph roots.
    content_rects: HashMap<NodeId, LayoutRect>,
    text: TextEngine,
    dirty_paragraphs: HashSet<NodeId>,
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
    /// A tree whose text engine uses the system fonts.
    pub fn new() -> Self {
        Self::with_font_source(FontSource::System)
    }

    pub(crate) fn with_font_source(source: FontSource) -> Self {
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
            content_rects: HashMap::new(),
            text: TextEngine::new(source),
            dirty_paragraphs: HashSet::new(),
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

    /// Content box (inside padding and border) of a laid-out paragraph root.
    pub fn content_rect(&self, id: NodeId) -> Option<LayoutRect> {
        self.content_rects.get(&id).copied()
    }

    /// Viewport of the last layout pass, if layout has run.
    pub(crate) fn last_viewport(&self) -> Option<Viewport> {
        self.last_viewport
    }

    /// The shaped paragraph rooted at `id`, if `id` is a paragraph root.
    pub fn paragraph(&self, id: NodeId) -> Option<&Paragraph> {
        self.text.get(id)
    }

    /// Number of shaping passes so far (for tests and diagnostics).
    pub fn text_builds(&self) -> u64 {
        self.text.builds()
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
                let reshape = node.props.style.text_shaping_differs(&props.style);
                node.props = props.clone();
                self.taffy
                    .set_style(node.layout_id, to_taffy(node.kind, &node.props.style))?;
                if reshape {
                    self.mark_paragraph_of(*id);
                    self.mark_paragraphs_within(*id);
                }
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
                self.mark_paragraph_of(*id);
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
            NodeKind::Text | NodeKind::RawText => self.taffy.new_leaf_with_context(style, id)?,
            NodeKind::Box => self.taffy.new_leaf(style)?,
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
        // Detached nodes are not shaped: insertion marks the paragraph they join.
        Ok(())
    }

    /// Only `box` children take part in flex layout; a `text` lays out its content
    /// inline (as one paragraph), so it never has Taffy children.
    fn has_layout_children(kind: NodeKind) -> bool {
        kind == NodeKind::Box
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
        let parent_kind = parent_node.kind;
        let child_node = self.nodes.get_mut(&child).expect("checked above");
        child_node.parent = Some(parent);
        if Self::has_layout_children(parent_kind) {
            // Every child of a `box` is a Taffy child, so indices match.
            self.taffy
                .insert_child_at_index(parent_layout, index, child_node.layout_id)?;
        }
        // The child may have joined a paragraph, or become a paragraph root itself, and
        // its inherited text style may have changed.
        self.mark_paragraph_of(child);
        self.mark_paragraphs_within(child);
        // A node marked while it was a root (e.g. `setText` before attaching) may have
        // just become inline.
        let stale: Vec<NodeId> = self
            .dirty_paragraphs
            .iter()
            .copied()
            .filter(|id| !self.is_paragraph_root(*id))
            .collect();
        for id in stale {
            self.dirty_paragraphs.remove(&id);
        }
        Ok(())
    }

    fn detach(&mut self, parent: NodeId, child: NodeId) -> Result<(), EngineError> {
        // The paragraph the child is leaving loses content.
        self.mark_paragraph_of(child);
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
        let parent_kind = parent_node.kind;
        let child_node = self
            .nodes
            .get_mut(&child)
            .ok_or(EngineError::UnknownNode(child))?;
        child_node.parent = None;
        if Self::has_layout_children(parent_kind) {
            self.taffy
                .remove_child(parent_layout, child_node.layout_id)?;
        }
        Ok(())
    }

    fn destroy_subtree(&mut self, id: NodeId) {
        let mut stack = vec![id];
        while let Some(current) = stack.pop() {
            if let Some(node) = self.nodes.remove(&current) {
                stack.extend(node.children.iter().copied());
                let _ = self.taffy.remove(node.layout_id);
                self.rects.remove(&current);
                self.content_rects.remove(&current);
                self.text.remove(current);
                self.dirty_paragraphs.remove(&current);
            }
        }
    }

    fn kind_of(&self, id: NodeId) -> Option<NodeKind> {
        self.nodes.get(&id).map(|n| n.kind)
    }

    fn parent_is_text(&self, id: NodeId) -> bool {
        self.nodes
            .get(&id)
            .and_then(|n| n.parent)
            .and_then(|p| self.kind_of(p))
            == Some(NodeKind::Text)
    }

    /// Whether `id` is a paragraph root: a `text` or `rawText` with no `text` parent.
    pub fn is_paragraph_root(&self, id: NodeId) -> bool {
        matches!(self.kind_of(id), Some(NodeKind::Text | NodeKind::RawText))
            && !self.parent_is_text(id)
    }

    /// The paragraph root that `id` belongs to (itself if it is one), if any.
    pub fn paragraph_root_of(&self, id: NodeId) -> Option<NodeId> {
        if !matches!(self.kind_of(id), Some(NodeKind::Text | NodeKind::RawText)) {
            return None;
        }
        let mut current = id;
        while self.parent_is_text(current) {
            current = self.nodes[&current].parent.expect("has a text parent");
        }
        Some(current)
    }

    fn mark_paragraph_of(&mut self, id: NodeId) {
        if let Some(root) = self.paragraph_root_of(id) {
            self.dirty_paragraphs.insert(root);
        }
    }

    /// Marks every paragraph root in the subtree of `id` (inherited style changes).
    fn mark_paragraphs_within(&mut self, id: NodeId) {
        let mut stack = vec![id];
        while let Some(current) = stack.pop() {
            if self.is_paragraph_root(current) {
                self.dirty_paragraphs.insert(current);
            }
            if let Some(node) = self.nodes.get(&current) {
                stack.extend(node.children.iter().copied());
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn dirty_paragraphs(&self) -> &HashSet<NodeId> {
        &self.dirty_paragraphs
    }

    #[cfg(test)]
    pub(crate) fn layout_child_count(&self, id: NodeId) -> usize {
        self.taffy.child_count(self.nodes[&id].layout_id)
    }

    /// Nearest value of a style property on `id` or its ancestors.
    fn inherited<T>(&self, id: NodeId, get: impl Fn(&Style) -> Option<T>) -> Option<T> {
        let mut current = Some(id);
        while let Some(cid) = current {
            let node = self.nodes.get(&cid)?;
            if let Some(v) = get(&node.props.style) {
                return Some(v);
            }
            current = node.parent;
        }
        None
    }

    fn resolve_span_style(&self, id: NodeId) -> SpanStyle {
        SpanStyle {
            font_size: self
                .inherited(id, |s| s.font_size)
                .unwrap_or(DEFAULT_FONT_SIZE),
            font_family: self
                .inherited(id, |s| s.font_family.clone())
                .unwrap_or_else(|| DEFAULT_FONT_FAMILY.to_owned()),
            font_weight: self
                .inherited(id, |s| s.font_weight.map(|w| w.value()))
                .unwrap_or(DEFAULT_FONT_WEIGHT),
            italic: self.inherited(id, |s| s.font_style) == Some(core_protocol::FontStyle::Italic),
            line_height: self.inherited(id, |s| s.line_height.map(|l| l.px())),
            letter_spacing: self.inherited(id, |s| s.letter_spacing).unwrap_or(0.0),
        }
    }

    /// Resolved text color of `id` (nearest ancestor `color`, default black).
    pub fn resolved_color(&self, id: NodeId) -> core_protocol::Color {
        self.inherited(id, |s| s.color)
            .unwrap_or(core_protocol::Color::BLACK)
    }

    pub(crate) fn paragraph_source(&self, root: NodeId) -> ParagraphSource {
        let mut source = ParagraphSource {
            root_style: self.resolve_span_style(root),
            span_nodes: vec![root],
            ..Default::default()
        };
        self.collect_inline(root, root, &mut source);
        source
    }

    /// Pre-order walk of a paragraph: concatenates runs and records nested spans.
    fn collect_inline(&self, id: NodeId, root: NodeId, source: &mut ParagraphSource) {
        let Some(node) = self.nodes.get(&id) else {
            return;
        };
        match node.kind {
            NodeKind::RawText => source.text.push_str(node.text.as_deref().unwrap_or("")),
            // A hidden nested text contributes nothing; a hidden root is handled by
            // layout (it gets no rect and is never painted).
            NodeKind::Text
                if id != root && node.props.style.display == Some(core_protocol::Display::None) => {
            }
            NodeKind::Text => {
                let span = (id != root).then(|| {
                    source.spans.push((
                        source.text.len()..source.text.len(),
                        self.resolve_span_style(id),
                    ));
                    source.span_nodes.push(id);
                    source.spans.len() - 1
                });
                for child in &node.children {
                    self.collect_inline(*child, root, source);
                }
                if let Some(index) = span {
                    source.spans[index].0.end = source.text.len();
                }
            }
            NodeKind::Box => {
                tracing::debug!("<box> #{id} inside <text> is not supported yet; skipped");
            }
        }
    }

    /// Re-shapes every dirty paragraph that is still a paragraph root.
    fn rebuild_dirty_paragraphs(&mut self) -> Result<(), EngineError> {
        for root in std::mem::take(&mut self.dirty_paragraphs) {
            if !self.is_paragraph_root(root) {
                self.text.remove(root);
                continue;
            }
            let source = self.paragraph_source(root);
            self.text.build(root, source);
            self.taffy.mark_dirty(self.nodes[&root].layout_id)?;
        }
        Ok(())
    }

    /// Recomputes layout if the tree or the viewport changed. Returns `true` if layout ran.
    pub fn compute_layout(&mut self, viewport: Viewport) -> Result<bool, EngineError> {
        if !self.layout_dirty && self.last_viewport == Some(viewport) {
            return Ok(false);
        }

        self.rebuild_dirty_paragraphs()?;

        let root = &self.nodes[&ROOT_NODE_ID];
        let mut root_style = to_taffy(root.kind, &root.props.style);
        root_style.size = Size {
            width: Dimension::length(viewport.width),
            height: Dimension::length(viewport.height),
        };
        let root_layout = root.layout_id;
        self.taffy.set_style(root_layout, root_style)?;

        let text = &mut self.text;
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
                    |known, available| match ctx {
                        Some(paragraph) => text.measure(*paragraph, known, available),
                        None => Size::ZERO,
                    },
                )
            },
        )?;

        self.collect_rects();
        self.finalize_paragraphs();
        self.layout_dirty = false;
        self.last_viewport = Some(viewport);
        self.generation += 1;
        Ok(true)
    }

    /// Line-breaks and aligns every laid-out paragraph at its final content width.
    fn finalize_paragraphs(&mut self) {
        for (id, content) in &self.content_rects {
            let align = self.nodes[id]
                .props
                .style
                .text_align
                .unwrap_or(TextAlign::Start);
            self.text.finalize(*id, content.width, align);
        }
    }

    /// Converts Taffy's parent-relative layouts into absolute window-space rects.
    /// Inline nodes (below a `text`) get no rect.
    fn collect_rects(&mut self) {
        self.rects.clear();
        self.content_rects.clear();
        let mut stack = vec![(ROOT_NODE_ID, 0.0f32, 0.0f32)];
        while let Some((id, ox, oy)) = stack.pop() {
            let node = &self.nodes[&id];
            // Hidden subtrees get no rect at all, so paint and hit-testing skip them
            // (Taffy would give them a zero-size layout at the parent's origin).
            if node.props.style.display == Some(core_protocol::Display::None) {
                continue;
            }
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
            if self.text.get(id).is_some() {
                let (p, b) = (layout.padding, layout.border);
                self.content_rects.insert(
                    id,
                    LayoutRect {
                        x: rect.x + p.left + b.left,
                        y: rect.y + p.top + b.top,
                        width: (rect.width - p.left - p.right - b.left - b.right).max(0.0),
                        height: (rect.height - p.top - p.bottom - b.top - b.bottom).max(0.0),
                    },
                );
            }
            if Self::has_layout_children(node.kind) {
                stack.extend(node.children.iter().map(|c| (*c, rect.x, rect.y)));
            }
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

    /// Nodes that exist but are not reachable from the root. The React renderer never
    /// sends nodes it leaves unattached, so a non-zero count after a commit is a leak.
    pub fn detached_count(&self) -> usize {
        let mut reachable = 0;
        self.walk(|_, _| reachable += 1);
        self.nodes.len() - reachable
    }

    /// Human-readable dump of the attached tree, for debugging (`ELECTRUST_DUMP_TREE=1`).
    /// Inline nodes (inside a paragraph) are listed without a rect.
    pub fn debug_dump(&self) -> String {
        let mut out = String::new();
        self.walk(|node, depth| {
            let label = match (&node.kind, &node.text) {
                (NodeKind::RawText, Some(t)) => format!("{t:?}"),
                (kind, _) => format!("<{kind:?}>").to_lowercase(),
            };
            let rect = self
                .layout_rect(node.id)
                .map(|r| format!(" @ ({:.0},{:.0}) {:.0}x{:.0}", r.x, r.y, r.width, r.height))
                .unwrap_or_default();
            out.push_str(&format!(
                "{:indent$}#{} {label}{rect}\n",
                "",
                node.id,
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
    fn counts_detached_nodes() {
        let mut tree = SceneTree::new();
        assert_eq!(tree.detached_count(), 0);

        // Created but never appended.
        let errors = tree.apply_batch(&batch(
            r#"[
            {"op":"createNode","id":1,"kind":"box"},
            {"op":"createNode","id":2,"kind":"box"},
            {"op":"appendChild","parent":0,"child":1}
        ]"#,
        ));
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(tree.detached_count(), 1);

        // A detached subtree counts every node in it.
        let errors = tree.apply_batch(&batch(
            r#"[
            {"op":"createNode","id":3,"kind":"box"},
            {"op":"createNode","id":4,"kind":"box"},
            {"op":"appendChild","parent":3,"child":4}
        ]"#,
        ));
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(tree.detached_count(), 3);

        // Attaching it, then removing it, destroys it: nothing is left detached
        // except node 2.
        let errors = tree.apply_batch(&batch(
            r#"[
            {"op":"appendChild","parent":1,"child":3},
            {"op":"removeChild","parent":1,"child":3}
        ]"#,
        ));
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(tree.detached_count(), 1);
    }

    #[test]
    fn hidden_nodes_take_no_space_and_have_no_rect() {
        let viewport = Viewport {
            width: 400.0,
            height: 300.0,
        };
        let mut tree = SceneTree::new();
        let errors = tree.apply_batch(&batch(
            r#"[
            {"op":"createNode","id":1,"kind":"box","props":{"style":{"height":20}}},
            {"op":"createNode","id":2,"kind":"box","props":{"style":{"height":20,"display":"none"}}},
            {"op":"createNode","id":3,"kind":"box","props":{"style":{"height":20}}},
            {"op":"createNode","id":4,"kind":"box","props":{"style":{"height":5}}},
            {"op":"appendChild","parent":2,"child":4},
            {"op":"appendChild","parent":0,"child":1},
            {"op":"appendChild","parent":0,"child":2},
            {"op":"appendChild","parent":0,"child":3}
        ]"#,
        ));
        assert!(errors.is_empty(), "{errors:?}");
        tree.compute_layout(viewport).unwrap();
        assert_eq!(tree.layout_rect(3).map(|r| r.y), Some(20.0));
        assert!(tree.layout_rect(2).is_none());
        assert!(tree.layout_rect(4).is_none());

        // Shown again: the hidden box takes its space back on the next layout.
        let errors = tree.apply_batch(&batch(
            r#"[{"op":"updateProps","id":2,"props":{"style":{"height":20}}}]"#,
        ));
        assert!(errors.is_empty(), "{errors:?}");
        tree.compute_layout(viewport).unwrap();
        assert_eq!(tree.layout_rect(2).map(|r| r.y), Some(20.0));
        assert!(tree.layout_rect(4).is_some());
        assert_eq!(tree.layout_rect(3).map(|r| r.y), Some(40.0));
    }

    #[test]
    fn hidden_nodes_are_never_hit() {
        let mut tree = SceneTree::new();
        // The hidden box comes later, so it would win an overlap if it were hittable.
        let errors = tree.apply_batch(&batch(
            r#"[
            {"op":"createNode","id":1,"kind":"box","props":{"style":{"width":50,"height":50},"listeners":["click"]}},
            {"op":"createNode","id":2,"kind":"box","props":{"style":{"width":50,"height":50,"display":"none"},"listeners":["click"]}},
            {"op":"createNode","id":3,"kind":"box","props":{"style":{"width":50,"height":50},"listeners":["click"]}},
            {"op":"appendChild","parent":2,"child":3},
            {"op":"appendChild","parent":0,"child":1},
            {"op":"appendChild","parent":0,"child":2}
        ]"#,
        ));
        assert!(errors.is_empty(), "{errors:?}");
        tree.compute_layout(Viewport {
            width: 400.0,
            height: 300.0,
        })
        .unwrap();
        assert_eq!(tree.hit_test(5.0, 5.0, EventKind::Click), Some(1));
        assert_eq!(tree.hit_path(5.0, 5.0), vec![ROOT_NODE_ID, 1]);
    }

    #[test]
    fn builds_tree_lays_out_and_hit_tests() {
        let mut tree = SceneTree::new();
        let errors = tree.apply_batch(&batch(
            r#"[
            {"op":"createNode","id":1,"kind":"box","props":{"style":{"padding":10,"flexDirection":"row","gap":5},"listeners":["pointerDown"]}},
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
        // The paragraph root gets a rect; its run is inline and has none.
        let text = tree.layout_rect(3).unwrap();
        assert!(text.x >= 65.0, "{text:?}");
        assert!(tree.layout_rect(4).is_none());
        // Hits over the run resolve to the enclosing listener, never to the run.
        let (cx, cy) = (text.x + 1.0, text.y + 1.0);
        assert_eq!(tree.hit_test(cx, cy, EventKind::PointerDown), Some(1));
        assert_eq!(tree.hit_path(cx, cy).last(), Some(&3));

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
