//! Text selection: at most one per tree (window), inside one selectable paragraph.
//!
//! The selection is a parley [`Selection`]: byte offsets plus affinities, never a
//! reference into layout data, so it survives re-shaping (cached clones) and re-breaking.
//! Positions and geometry are resolved against the current layout when used.
//!
//! Offsets cross the bridge as UTF-16 code units (JS string indices); inside, they are
//! UTF-8 byte offsets snapped to cluster boundaries.
//!
//! Every change goes through [`SceneTree::update_selection`], which marks the paragraph
//! roots involved for repainting (the highlight and caret are part of the root's cached
//! drawing) and records the change for `selectionChange` events unless it came from
//! `setSelection`.

use core_protocol::{NodeId, SelectionRequest, UserSelect};
use parley::editing::{Cursor, Selection};
use parley::{Affinity, Layout};

use crate::SceneTree;

/// The selection of one paragraph.
#[derive(Debug, Clone, Copy)]
pub(crate) struct TextSelection {
    pub(crate) root: NodeId,
    pub(crate) selection: Selection,
}

/// A paragraph's selection changed through input or a content change. `selection` is
/// the new (anchor, focus) in UTF-16 code units, or `None` when it was cleared.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SelectionChange {
    pub root: NodeId,
    pub selection: Option<(u32, u32)>,
}

impl SceneTree {
    /// Whether `id` is a laid-out paragraph root whose resolved `userSelect` is `text`.
    pub fn is_selectable(&self, id: NodeId) -> bool {
        self.is_paragraph_root(id)
            && self.paragraph(id).is_some()
            && self.content_rect(id).is_some()
            && self.inherited(id, |s| s.user_select) == Some(UserSelect::Text)
    }

    /// The selectable paragraph root under (`x`, `y`), if the topmost node there is one.
    pub fn selectable_paragraph_at(&self, x: f32, y: f32) -> Option<NodeId> {
        self.hit_path(x, y)
            .last()
            .copied()
            .filter(|id| self.is_selectable(*id))
    }

    /// The window's selection: paragraph root, anchor and focus in UTF-16 code units.
    pub fn selection(&self) -> Option<(NodeId, u32, u32)> {
        let current = self.selection?;
        let (anchor, focus) = self.utf16_offsets(&current)?;
        Some((current.root, anchor, focus))
    }

    /// Places a collapsed selection in `root` at the caret position closest to
    /// (`x`, `y`) (window coordinates). Returns `false` if `root` is not selectable.
    pub fn select_at(&mut self, root: NodeId, x: f32, y: f32) -> bool {
        self.select_with(root, x, y, |layout, x, y| {
            Selection::from_point(layout, x, y)
        })
    }

    /// Selects the word under (`x`, `y`) in `root` (double click).
    pub fn select_word_at(&mut self, root: NodeId, x: f32, y: f32) -> bool {
        self.select_with(root, x, y, |layout, x, y| {
            Selection::word_from_point(layout, x, y)
        })
    }

    /// Moves the focus of the current selection to the position closest to (`x`, `y`),
    /// even outside its paragraph, keeping the anchor. Returns `false` when there is
    /// no selection.
    pub fn extend_selection_to(&mut self, x: f32, y: f32) -> bool {
        let Some(current) = self.selection else {
            return false;
        };
        let (Some(paragraph), Some((lx, ly))) = (
            self.paragraph(current.root),
            self.local_point(current.root, x, y),
        ) else {
            return false;
        };
        let layout = &paragraph.layout;
        let selection = current
            .selection
            .refresh(layout)
            .extend_to_point(layout, lx, ly);
        self.update_selection(
            Some(TextSelection {
                root: current.root,
                selection,
            }),
            true,
        );
        true
    }

    /// Clears the window's selection (a press that starts no selection).
    pub fn clear_selection(&mut self) {
        self.update_selection(None, true);
    }

    /// Changes since the previous call, at most one per paragraph root (the latest),
    /// in order of first change. The shell turns them into `selectionChange` events.
    pub fn take_selection_changes(&mut self) -> Vec<SelectionChange> {
        std::mem::take(&mut self.selection_changes)
    }

    /// Queues a `setSelection` command; it is resolved after the next layout, so it can
    /// target a paragraph created or changed in the same batch.
    pub(crate) fn request_selection(&mut self, root: NodeId, request: SelectionRequest) {
        self.pending_selection = Some((root, request));
    }

    /// Called at the end of every full layout: clears a selection whose paragraph is
    /// gone or no longer selectable, clamps it to changed text, then applies a pending
    /// `setSelection` (silently).
    pub(crate) fn sync_selection_after_layout(&mut self) {
        if let Some(current) = self.selection {
            if !self.is_selectable(current.root) {
                self.update_selection(None, true);
            } else if let Some(paragraph) = self.paragraph(current.root) {
                let selection = current.selection.refresh(&paragraph.layout);
                self.update_selection(
                    Some(TextSelection {
                        root: current.root,
                        selection,
                    }),
                    true,
                );
            }
        }
        if let Some((root, request)) = self.pending_selection.take() {
            self.apply_selection_request(root, request);
        }
    }

    fn apply_selection_request(&mut self, root: NodeId, request: SelectionRequest) {
        match request {
            SelectionRequest::Clear => {
                if self.selection.is_some_and(|s| s.root == root) {
                    self.update_selection(None, false);
                }
            }
            SelectionRequest::Range { start, end } => {
                if !self.is_selectable(root) {
                    tracing::debug!("setSelection on #{root} ignored: not a selectable paragraph");
                    return;
                }
                let Some(paragraph) = self.paragraph(root) else {
                    return;
                };
                let text = paragraph.text();
                let layout = &paragraph.layout;
                let cursor = |offset: u32| {
                    Cursor::from_byte_index(
                        layout,
                        utf16_to_byte(text, offset),
                        Affinity::Downstream,
                    )
                };
                let selection = Selection::new(cursor(start), cursor(end));
                self.update_selection(Some(TextSelection { root, selection }), false);
            }
        }
    }

    fn select_with(
        &mut self,
        root: NodeId,
        x: f32,
        y: f32,
        select: impl Fn(&Layout<u32>, f32, f32) -> Selection,
    ) -> bool {
        if !self.is_selectable(root) {
            return false;
        }
        let (Some(paragraph), Some((lx, ly))) =
            (self.paragraph(root), self.local_point(root, x, y))
        else {
            return false;
        };
        let selection = select(&paragraph.layout, lx, ly);
        self.update_selection(Some(TextSelection { root, selection }), true);
        true
    }

    /// (`x`, `y`) in the coordinates of `root`'s content box (where its lines are laid
    /// out). Scroll offsets are already part of the rects.
    fn local_point(&self, root: NodeId, x: f32, y: f32) -> Option<(f32, f32)> {
        let content = self.content_rect(root)?;
        Some((x - content.x, y - content.y))
    }

    /// Anchor and focus of `s` in UTF-16 code units of its paragraph's text.
    fn utf16_offsets(&self, s: &TextSelection) -> Option<(u32, u32)> {
        let text = self.paragraph(s.root)?.text();
        Some((
            byte_to_utf16(text, s.selection.anchor().index()),
            byte_to_utf16(text, s.selection.focus().index()),
        ))
    }

    /// The only place the selection changes. Marks the old and new paragraph roots for
    /// repainting when anything visible changed, and, when `notify`, records the change
    /// of each root whose offsets changed.
    fn update_selection(&mut self, next: Option<TextSelection>, notify: bool) {
        let previous = self.selection;
        let same_cursors = match (previous, next) {
            (None, None) => true,
            (Some(a), Some(b)) => {
                a.root == b.root
                    && a.selection.anchor() == b.selection.anchor()
                    && a.selection.focus() == b.selection.focus()
            }
            _ => false,
        };
        let before = previous.and_then(|s| Some((s.root, self.reported_offsets(s.root)?)));
        self.selection = next;
        // Offsets as last reported (or set): compared below to decide on events.
        let after = next.and_then(|s| Some((s.root, self.utf16_offsets(&s)?)));
        if let Some((root, offsets)) = after {
            self.selection_offsets = Some((root, offsets));
        } else {
            self.selection_offsets = None;
        }
        if same_cursors && before == after {
            return;
        }
        self.generation += 1;
        for root in previous.iter().chain(next.iter()).map(|s| s.root) {
            if self.nodes.contains_key(&root) {
                self.paint_dirty.insert(root);
            }
        }
        if !notify || before == after {
            return;
        }
        if let Some((old_root, _)) = before
            && after.is_none_or(|(root, _)| root != old_root)
        {
            self.record_selection_change(SelectionChange {
                root: old_root,
                selection: None,
            });
        }
        if let Some((root, offsets)) = after {
            self.record_selection_change(SelectionChange {
                root,
                selection: Some(offsets),
            });
        }
    }

    /// The UTF-16 offsets last stored for `root`'s selection. They are computed when
    /// the selection is set, so a text change can be detected by comparing them with
    /// offsets computed from the new text.
    fn reported_offsets(&self, root: NodeId) -> Option<(u32, u32)> {
        self.selection_offsets
            .filter(|(r, _)| *r == root)
            .map(|(_, offsets)| offsets)
    }

    fn record_selection_change(&mut self, change: SelectionChange) {
        match self
            .selection_changes
            .iter_mut()
            .find(|c| c.root == change.root)
        {
            Some(existing) => *existing = change,
            None => self.selection_changes.push(change),
        }
    }
}

/// UTF-16 length of `text[..byte]` (`byte` is clamped to the text and to a char start).
pub(crate) fn byte_to_utf16(text: &str, byte: usize) -> u32 {
    let mut end = byte.min(text.len());
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text[..end].encode_utf16().count() as u32
}

/// Byte offset of the UTF-16 `offset`, clamped to the text. An offset inside a
/// surrogate pair maps to the start of its character; the layout then snaps it to the
/// start of its cluster.
pub(crate) fn utf16_to_byte(text: &str, offset: u32) -> usize {
    let mut units = 0u32;
    for (byte, c) in text.char_indices() {
        let next = units + c.len_utf16() as u32;
        if next > offset {
            return byte;
        }
        units = next;
    }
    text.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf16_mapping() {
        let text = "a👍é";
        assert_eq!(byte_to_utf16(text, 0), 0);
        assert_eq!(byte_to_utf16(text, 1), 1);
        assert_eq!(byte_to_utf16(text, 5), 3);
        assert_eq!(byte_to_utf16(text, 7), 4);
        assert_eq!(byte_to_utf16(text, 99), 4);
        assert_eq!(utf16_to_byte(text, 0), 0);
        assert_eq!(utf16_to_byte(text, 1), 1);
        assert_eq!(utf16_to_byte(text, 2), 1, "inside the surrogate pair");
        assert_eq!(utf16_to_byte(text, 3), 5);
        assert_eq!(utf16_to_byte(text, 4), 7);
        assert_eq!(utf16_to_byte(text, 99), 7);
    }
}
