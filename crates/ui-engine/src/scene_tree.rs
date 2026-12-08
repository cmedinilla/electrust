//! The retained scene tree and the application of UI command batches.
//!
//! Text model: a `text` node whose parent is not a `text` (and a `rawText` with no
//! `text` parent) is a *paragraph root*: one Taffy leaf measured by the text engine.
//! Everything below a `text` is *inline*: it stays in the scene tree but never becomes
//! a Taffy child, so it has no layout rect of its own.
//!
//! Scrolling: a `box` with `overflow: "scroll"` owns a scroll offset that lives here,
//! not in Taffy. Rects of its descendants are shifted by minus that offset, so paint
//! and hit-testing see content where it is drawn. Changing an offset only re-collects
//! rects; Taffy layout is not recomputed.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

use core_protocol::{
    NodeId, NodeKind, Overflow, Props, ROOT_NODE_ID, SelectionRequest, Style, TextAlign, UiCommand,
};
use taffy::prelude::*;

use crate::EngineError;
use crate::layout::{LayoutRect, Viewport, to_taffy};
use crate::selection::{SelectionChange, TextSelection};
use crate::text::{
    DEFAULT_FONT_FAMILY, DEFAULT_FONT_SIZE, DEFAULT_FONT_WEIGHT, FontData, FontSource, Paragraph,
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

/// A scroll container's offset changed (from input, `scrollTo` or clamping).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScrollChange {
    pub id: NodeId,
    /// The new offset, in logical px.
    pub x: f32,
    pub y: f32,
}

/// Scroll position of one scroll container.
#[derive(Debug, Clone, Copy, Default)]
struct ScrollState {
    offset: (f32, f32),
    /// Reachable range from the last layout: the offset stays within `0..=range`.
    range: (f32, f32),
    /// A `scrollTo` waiting for the next layout, per axis.
    requested: (Option<f32>, Option<f32>),
}

impl ScrollState {
    fn clamp(&self, (x, y): (f32, f32)) -> (f32, f32) {
        (x.clamp(0.0, self.range.0), y.clamp(0.0, self.range.1))
    }
}

/// Retained scene tree + mirrored Taffy tree + cached absolute layout.
pub struct SceneTree {
    pub(crate) nodes: HashMap<NodeId, Node>,
    /// Leaf context = the paragraph root the leaf measures (for `text`/`rawText`).
    taffy: TaffyTree<NodeId>,
    rects: HashMap<NodeId, LayoutRect>,
    /// Content boxes (inside padding and border) of laid-out paragraph roots.
    content_rects: HashMap<NodeId, LayoutRect>,
    text: TextEngine,
    dirty_paragraphs: HashSet<NodeId>,
    last_viewport: Option<Viewport>,
    layout_dirty: bool,
    /// Only scroll offsets changed: rects must be re-collected, Taffy layout is valid.
    rects_dirty: bool,
    scroll: HashMap<NodeId, ScrollState>,
    /// Offsets changed since the last [`SceneTree::take_scroll_changes`], last value
    /// per node, in order of first change.
    scroll_changes: Vec<ScrollChange>,
    /// Incremented on every change that requires a repaint.
    pub(crate) generation: u64,
    /// The window's selection (see `selection.rs`).
    pub(crate) selection: Option<TextSelection>,
    /// UTF-16 (anchor, focus) of `selection` when it was last set, by root.
    pub(crate) selection_offsets: Option<(NodeId, (u32, u32))>,
    /// A `setSelection` waiting for the next layout.
    pub(crate) pending_selection: Option<(NodeId, SelectionRequest)>,
    /// Selection changes since the last [`SceneTree::take_selection_changes`].
    pub(crate) selection_changes: Vec<SelectionChange>,
    /// Each painted node's own drawing, encoded in its local coordinates (see `paint`).
    pub(crate) paint_cache: HashMap<NodeId, CachedPaint>,
    /// Nodes whose drawing inputs changed since they were last encoded. Every change
    /// that can alter what a node draws must add a mark here, including changes to
    /// another node whose style it reads: today `color`, `selectionColor` and
    /// `caretColor`, which are inherited, and the window's selection (see
    /// `selection.rs`). A new property read across nodes must mark the nodes reading it.
    pub(crate) paint_dirty: HashSet<NodeId>,
    /// Number of fragments encoded so far (for tests and diagnostics).
    pub(crate) paint_encodes: u64,
}

/// A node's cached drawing and the layout it was encoded for.
pub(crate) struct CachedPaint {
    /// Border-box size.
    pub(crate) size: (f32, f32),
    /// A paragraph root's content box, relative to its border box.
    pub(crate) content: Option<LayoutRect>,
    /// `None` when the node draws nothing.
    pub(crate) fragment: Option<vello::Scene>,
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
            rects_dirty: false,
            scroll: HashMap::new(),
            scroll_changes: Vec::new(),
            generation: 0,
            selection: None,
            selection_offsets: None,
            pending_selection: None,
            selection_changes: Vec::new(),
            paint_cache: HashMap::new(),
            paint_dirty: HashSet::new(),
            paint_encodes: 0,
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

    /// Current scroll offset of a scroll container, in logical px.
    pub fn scroll_offset(&self, id: NodeId) -> Option<(f32, f32)> {
        self.scroll.get(&id).map(|s| s.offset)
    }

    /// Offset changes since the previous call, at most one per container. The shell
    /// turns them into `scroll` events after layout.
    pub fn take_scroll_changes(&mut self) -> Vec<ScrollChange> {
        std::mem::take(&mut self.scroll_changes)
    }

    fn record_scroll_change(&mut self, id: NodeId, (x, y): (f32, f32)) {
        let change = ScrollChange { id, x, y };
        match self.scroll_changes.iter_mut().find(|c| c.id == id) {
            Some(existing) => *existing = change,
            None => self.scroll_changes.push(change),
        }
    }

    fn is_scroll_container(node: &Node) -> bool {
        Self::has_layout_children(node.kind) && node.props.style.overflow == Some(Overflow::Scroll)
    }

    /// Scrolls by (`dx`, `dy`) logical px the deepest scroll container under (`x`, `y`)
    /// that can still move in that direction, so nested containers chain outwards at
    /// their edges. Returns the container that moved, if any. The new rects apply on
    /// the next [`SceneTree::compute_layout`].
    pub fn scroll_by(&mut self, x: f32, y: f32, dx: f32, dy: f32) -> Option<NodeId> {
        let target = self.hit_path(x, y).into_iter().rev().find_map(|id| {
            let state = self.scroll.get(&id)?;
            let (ox, oy) = state.offset;
            let next = state.clamp((ox + dx, oy + dy));
            (next != state.offset && Self::is_scroll_container(self.nodes.get(&id)?))
                .then_some((id, next))
        })?;
        let (id, next) = target;
        if let Some(state) = self.scroll.get_mut(&id) {
            state.offset = next;
        }
        self.record_scroll_change(id, next);
        self.rects_dirty = true;
        Some(id)
    }

    /// The shaped paragraph rooted at `id`, if `id` is a paragraph root.
    pub fn paragraph(&self, id: NodeId) -> Option<&Paragraph> {
        self.text.get(id)
    }

    /// Number of shaping passes so far (for tests and diagnostics).
    pub fn text_builds(&self) -> u64 {
        self.text.builds()
    }

    /// Number of node drawings encoded by `paint` so far (for tests and diagnostics).
    pub fn paint_encodes(&self) -> u64 {
        self.paint_encodes
    }

    /// Number of nodes with a cached drawing entry.
    #[cfg(test)]
    pub(crate) fn cached_paint_len(&self) -> usize {
        self.paint_cache.len()
    }

    /// Marks for re-encoding every node in the subtree of `id` that draws itself, and
    /// the paragraph root that draws `id` if it is inline.
    fn mark_paint_subtree(&mut self, id: NodeId) {
        if let Some(root) = self.paragraph_root_of(id) {
            self.paint_dirty.insert(root);
        }
        let mut stack = vec![id];
        while let Some(current) = stack.pop() {
            let Some(node) = self.nodes.get(&current) else {
                continue;
            };
            // Inline nodes are drawn by their paragraph root, marked above or here.
            if !self.parent_is_text(current) {
                self.paint_dirty.insert(current);
            }
            stack.extend(node.children.iter().copied());
        }
    }

    /// Marks for re-encoding every paragraph root in the subtree of `id`, and the
    /// paragraph root that draws `id` if it is inline.
    fn mark_paint_paragraphs_within(&mut self, id: NodeId) {
        if let Some(root) = self.paragraph_root_of(id) {
            self.paint_dirty.insert(root);
        }
        let mut stack = vec![id];
        while let Some(current) = stack.pop() {
            if self.is_paragraph_root(current) {
                self.paint_dirty.insert(current);
            }
            if let Some(node) = self.nodes.get(&current) {
                stack.extend(node.children.iter().copied());
            }
        }
    }

    /// Number of line-breaking passes so far (cache and memo hits do not count).
    pub fn text_line_breaks(&self) -> u64 {
        self.text.line_breaks()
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
                let old = &node.props.style;
                // Inherited `color` is read by glyphs and color-less shadows of any node.
                let recolor = old.color != props.style.color;
                // The selection colors are read by paragraph roots only.
                let reselect_colors = old.selection_color != props.style.selection_color
                    || old.caret_color != props.style.caret_color;
                node.props = props.clone();
                self.taffy
                    .set_style(node.layout_id, to_taffy(node.kind, &node.props.style))?;
                if !Self::is_scroll_container(node) {
                    self.scroll.remove(id);
                }
                if reshape {
                    self.mark_paragraph_of(*id);
                    self.mark_paragraphs_within(*id);
                }
                // An inline span is drawn by its paragraph root.
                let drawn_by = self.paragraph_root_of(*id).unwrap_or(*id);
                self.paint_dirty.insert(drawn_by);
                if reselect_colors {
                    self.mark_paint_paragraphs_within(*id);
                }
                if recolor {
                    self.mark_paint_subtree(*id);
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
            UiCommand::ScrollTo { id, x, y } => {
                let node = self.nodes.get(id).ok_or(EngineError::UnknownNode(*id))?;
                if Self::is_scroll_container(node) {
                    // Resolved after the next layout, so it can reach content added in
                    // the same batch.
                    let state = self.scroll.entry(*id).or_default();
                    state.requested = (x.or(state.requested.0), y.or(state.requested.1));
                }
                Ok(())
            }
            UiCommand::SetSelection { id, selection } => {
                if !self.nodes.contains_key(id) {
                    return Err(EngineError::UnknownNode(*id));
                }
                self.request_selection(*id, *selection);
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
            // The moved subtree may inherit a different `color` under its new parent.
            self.mark_paint_subtree(child);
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
                self.scroll.remove(&current);
                self.scroll_changes.retain(|c| c.id != current);
                self.paint_cache.remove(&current);
                self.paint_dirty.remove(&current);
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

    /// Registers a font file under `face.family` for this tree's text. Every paragraph
    /// is re-shaped on the next layout, so text shaped with a fallback picks it up.
    pub fn register_font(
        &mut self,
        data: &FontData,
        face: &core_protocol::FontFace,
    ) -> Result<(), EngineError> {
        if self.text.register_font(data, face) == 0 {
            return Err(EngineError::InvalidFont {
                family: face.family.clone(),
            });
        }
        let roots: Vec<NodeId> = self
            .nodes
            .keys()
            .copied()
            .filter(|&id| self.is_paragraph_root(id))
            .collect();
        self.dirty_paragraphs.extend(roots);
        self.layout_dirty = true;
        Ok(())
    }

    /// A tree whose shaping cache holds at most `capacity` layouts.
    #[cfg(test)]
    pub(crate) fn with_shape_cache_capacity(source: FontSource, capacity: usize) -> Self {
        let mut tree = Self::with_font_source(source);
        tree.text = TextEngine::with_shape_cache_capacity(source, capacity);
        tree
    }

    #[cfg(test)]
    pub(crate) fn text_engine_mut(&mut self) -> &mut TextEngine {
        &mut self.text
    }

    #[cfg(test)]
    pub(crate) fn shape_cache_len(&self) -> usize {
        self.text.shape_cache_len()
    }

    #[cfg(test)]
    pub(crate) fn first_system_family(&mut self) -> Option<String> {
        self.text.first_system_family()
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
    pub(crate) fn inherited<T>(&self, id: NodeId, get: impl Fn(&Style) -> Option<T>) -> Option<T> {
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
            lang: self.inherited(id, |s| s.lang.as_ref().map(|l| l.as_str().to_owned())),
        }
    }

    /// Resolved text color of `id` (nearest ancestor `color`, default black).
    pub fn resolved_color(&self, id: NodeId) -> core_protocol::Color {
        self.inherited(id, |s| s.color)
            .unwrap_or(core_protocol::Color::BLACK)
    }

    pub(crate) fn paragraph_source(&self, root: NodeId) -> ParagraphSource {
        let mut source = ParagraphSource {
            direction: self.inherited(root, |s| s.direction).unwrap_or_default(),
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
            self.paint_dirty.insert(root);
            self.taffy.mark_dirty(self.nodes[&root].layout_id)?;
        }
        Ok(())
    }

    /// Recomputes layout if the tree or the viewport changed, or only re-collects rects
    /// if just scroll offsets changed. Returns `true` if rects changed.
    pub fn compute_layout(&mut self, viewport: Viewport) -> Result<bool, EngineError> {
        if !self.layout_dirty && self.last_viewport == Some(viewport) {
            if !self.rects_dirty {
                return Ok(false);
            }
            self.collect_rects();
            self.generation += 1;
            return Ok(true);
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
        self.sync_selection_after_layout();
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

    /// Converts Taffy's parent-relative layouts into absolute window-space rects,
    /// shifting the content of scroll containers by their offsets (after resolving
    /// pending `scrollTo` requests and clamping to the new ranges).
    /// Inline nodes (below a `text`) get no rect.
    fn collect_rects(&mut self) {
        self.rects_dirty = false;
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
            let (sx, sy) = if Self::is_scroll_container(node) {
                let range = (layout.scroll_width(), layout.scroll_height());
                let state = self.scroll.entry(id).or_default();
                state.range = range;
                let wanted = (
                    state.requested.0.take().unwrap_or(state.offset.0),
                    state.requested.1.take().unwrap_or(state.offset.1),
                );
                let next = state.clamp(wanted);
                let changed = next != state.offset;
                state.offset = next;
                if changed {
                    self.record_scroll_change(id, next);
                }
                next
            } else {
                (0.0, 0.0)
            };
            let node = &self.nodes[&id];
            if Self::has_layout_children(node.kind) {
                stack.extend(node.children.iter().map(|c| (*c, rect.x - sx, rect.y - sy)));
            }
        }
    }

    /// Children of `id` in paint order: ascending `zIndex` (default 0), ties in tree order.
    /// Paint draws them in this order and hit-testing searches them in reverse, so what
    /// is drawn on top is what is hit. Borrowed (no sort) when no child sets `zIndex`.
    pub fn children_in_paint_order(&self, id: NodeId) -> Cow<'_, [NodeId]> {
        let Some(node) = self.nodes.get(&id) else {
            return Cow::Borrowed(&[]);
        };
        let z_index = |child: &NodeId| {
            self.nodes
                .get(child)
                .and_then(|n| n.props.style.z_index)
                .unwrap_or(0)
        };
        if node.children.iter().all(|c| z_index(c) == 0) {
            return Cow::Borrowed(&node.children);
        }
        let mut ordered = node.children.clone();
        // Stable: equal `zIndex` keeps tree order.
        ordered.sort_by_key(z_index);
        Cow::Owned(ordered)
    }

    /// Depth-first walk in tree order (parent before children, siblings in order).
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
