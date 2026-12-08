//! Pointer input of one window, shared by the windowed and headless paths: hover,
//! pointer events and selection (press, drag, double click, shift+press).
//!
//! Every method takes input that is already in logical px, expects the tree's layout
//! to be current, and returns the events to dispatch, in order. Nothing here talks to
//! winit or V8, so the rules are unit-tested directly.

use std::time::{Duration, Instant};

use core_protocol::{EventKind, NodeId, PointerButton, UiEvent, WindowId};
use ui_engine::SceneTree;

/// Two primary presses closer than this in time and space are a double click.
pub const DOUBLE_CLICK_TIME: Duration = Duration::from_millis(500);
pub const DOUBLE_CLICK_DISTANCE: f32 = 4.0;

#[derive(Debug, Default)]
pub struct PointerInput {
    /// Pointer position in logical px; `None` outside the window.
    pub cursor: Option<(f32, f32)>,
    pub hovered: Option<NodeId>,
    shift: bool,
    /// A selection drag is in progress: it captures pointer moves.
    dragging: bool,
    /// Time and position of the last primary press that can start a double click.
    last_press: Option<(Instant, f32, f32)>,
}

impl PointerInput {
    pub fn set_shift(&mut self, shift: bool) {
        self.shift = shift;
    }

    pub fn is_dragging(&self) -> bool {
        self.dragging
    }

    /// The pointer moved to (`x`, `y`). During a selection drag it extends the selection
    /// and leaves hover alone; otherwise it updates hover.
    pub fn moved(
        &mut self,
        window: WindowId,
        tree: &mut SceneTree,
        x: f32,
        y: f32,
    ) -> Vec<UiEvent> {
        self.cursor = Some((x, y));
        if self.dragging {
            tree.extend_selection_to(x, y);
            return selection_events(window, tree, Some((x, y)));
        }
        self.hover(window, tree)
    }

    /// The pointer left the window: ends a drag and leaves the hovered node.
    pub fn left(&mut self, window: WindowId) -> Vec<UiEvent> {
        self.dragging = false;
        let events = self
            .hovered
            .take()
            .map(|prev| self.event(window, prev, EventKind::PointerLeave, None))
            .into_iter()
            .collect();
        self.cursor = None;
        events
    }

    /// Recomputes the hovered node from the pointer position (after a move, a scroll or
    /// the end of a drag): `pointerLeave` to the old one if it listens, `pointerEnter`
    /// to the new one.
    pub fn hover(&mut self, window: WindowId, tree: &SceneTree) -> Vec<UiEvent> {
        let Some((x, y)) = self.cursor else {
            return Vec::new();
        };
        let hovered = tree.hit_test(x, y, EventKind::PointerEnter);
        if hovered == self.hovered {
            return Vec::new();
        }
        let mut events = Vec::new();
        if let Some(prev) = self.hovered
            && tree
                .node(prev)
                .is_some_and(|n| n.props.listeners.contains(&EventKind::PointerLeave))
        {
            events.push(self.event(window, prev, EventKind::PointerLeave, None));
        }
        if let Some(next) = hovered {
            events.push(self.event(window, next, EventKind::PointerEnter, None));
        }
        self.hovered = hovered;
        events
    }

    /// A button was pressed or released at the current pointer position.
    pub fn button(
        &mut self,
        window: WindowId,
        tree: &mut SceneTree,
        pressed: bool,
        button: PointerButton,
        now: Instant,
    ) -> Vec<UiEvent> {
        let Some((x, y)) = self.cursor else {
            return Vec::new();
        };
        let primary = button == PointerButton::Primary;
        if pressed && primary {
            self.select_on_press(tree, x, y, now);
        }
        let kind = if pressed {
            EventKind::PointerDown
        } else {
            EventKind::PointerUp
        };
        let mut events: Vec<UiEvent> = tree
            .hit_test(x, y, kind)
            .map(|target| self.event(window, target, kind, Some(button)))
            .into_iter()
            .collect();
        if !pressed
            && primary
            && let Some(target) = tree.hit_test(x, y, EventKind::Click)
        {
            events.push(self.event(window, target, EventKind::Click, Some(button)));
        }
        events.extend(selection_events(window, tree, Some((x, y))));
        if !pressed && primary && self.dragging {
            self.dragging = false;
            // Hover was frozen during the drag.
            events.extend(self.hover(window, tree));
        }
        events
    }

    fn select_on_press(&mut self, tree: &mut SceneTree, x: f32, y: f32, now: Instant) {
        let double = self.last_press.is_some_and(|(at, px, py)| {
            now.duration_since(at) <= DOUBLE_CLICK_TIME
                && (x - px).hypot(y - py) <= DOUBLE_CLICK_DISTANCE
        });
        // A third press starts over instead of being a second double click.
        self.last_press = (!double).then_some((now, x, y));
        let Some(root) = tree.selectable_paragraph_at(x, y) else {
            tree.clear_selection();
            return;
        };
        let extend = self.shift && tree.selection().is_some_and(|(r, ..)| r == root);
        self.dragging = if double {
            tree.select_word_at(root, x, y)
        } else if extend {
            tree.extend_selection_to(x, y)
        } else {
            tree.select_at(root, x, y)
        };
    }

    fn event(
        &self,
        window: WindowId,
        target: NodeId,
        kind: EventKind,
        button: Option<PointerButton>,
    ) -> UiEvent {
        let (x, y) = self.cursor.unwrap_or_default();
        UiEvent {
            window,
            target,
            kind,
            x,
            y,
            button,
            scroll_x: None,
            scroll_y: None,
            selection_start: None,
            selection_end: None,
        }
    }
}

/// Drains `tree`'s selection changes into `selectionChange` events for the paragraph
/// roots that still exist and listen for them. `pointer` is the pointer position when
/// input caused the changes; otherwise events carry (0, 0).
pub fn selection_events(
    window: WindowId,
    tree: &mut SceneTree,
    pointer: Option<(f32, f32)>,
) -> Vec<UiEvent> {
    let (x, y) = pointer.unwrap_or_default();
    tree.take_selection_changes()
        .into_iter()
        .filter(|change| {
            tree.node(change.root)
                .is_some_and(|n| n.props.listeners.contains(&EventKind::SelectionChange))
        })
        .map(|change| UiEvent {
            window,
            target: change.root,
            kind: EventKind::SelectionChange,
            x,
            y,
            button: None,
            scroll_x: None,
            scroll_y: None,
            selection_start: change.selection.map(|s| s.0),
            selection_end: change.selection.map(|s| s.1),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use core_protocol::{FontFace, MAIN_WINDOW_ID, UiBatch};
    use ui_engine::{FontData, Viewport};

    use super::*;

    const VIEWPORT: Viewport = Viewport {
        width: 400.0,
        height: 300.0,
    };

    /// Button #1 (`onClick`, `onPointerDown`, `onPointerUp`) holding a selectable,
    /// listening paragraph #2 "hello world"; button #4 (`onPointerEnter`) below it.
    fn tree() -> SceneTree {
        let mut tree = SceneTree::new();
        let face = FontFace {
            family: "Inter".to_owned(),
            src: "fonts/test.ttf".to_owned(),
            weight: None,
            style: None,
        };
        let font = include_bytes!("../../ui-engine/testdata/fonts/InterSubset-Regular.ttf");
        tree.register_font(&FontData::new(font.to_vec()), &face)
            .unwrap();
        let batch: UiBatch = serde_json::from_str(
            r#"[{"op":"createNode","id":1,"kind":"box","props":{"style":{"width":300,"padding":10},"listeners":["click","pointerDown","pointerUp"]}},
                {"op":"createNode","id":2,"kind":"text","props":{"style":{"fontFamily":"Inter","fontSize":20,"userSelect":"text"},"listeners":["selectionChange"]}},
                {"op":"createNode","id":3,"kind":"rawText"},
                {"op":"setText","id":3,"text":"hello world"},
                {"op":"appendChild","parent":2,"child":3},
                {"op":"appendChild","parent":1,"child":2},
                {"op":"createNode","id":4,"kind":"box","props":{"style":{"width":300,"height":40},"listeners":["pointerEnter","pointerLeave"]}},
                {"op":"appendChild","parent":0,"child":1},
                {"op":"appendChild","parent":0,"child":4}]"#,
        )
        .unwrap();
        assert!(tree.apply_batch(&batch).is_empty());
        tree.compute_layout(VIEWPORT).unwrap();
        tree
    }

    /// A point inside paragraph #2, `fraction` of the way across its text.
    fn in_text(tree: &SceneTree, fraction: f32) -> (f32, f32) {
        let content = tree.content_rect(2).unwrap();
        (
            content.x + content.width * fraction,
            content.y + content.height / 2.0,
        )
    }

    fn kinds(events: &[UiEvent]) -> Vec<(NodeId, EventKind)> {
        events.iter().map(|e| (e.target, e.kind)).collect()
    }

    const W: WindowId = MAIN_WINDOW_ID;

    #[test]
    fn selecting_while_a_button_listens() {
        let mut tree = tree();
        let mut input = PointerInput::default();
        let t0 = Instant::now();
        let (x0, y) = in_text(&tree, 0.0);
        input.moved(W, &mut tree, x0, y);
        let down = input.button(W, &mut tree, true, PointerButton::Primary, t0);
        assert_eq!(
            kinds(&down),
            [(1, EventKind::PointerDown), (2, EventKind::SelectionChange)]
        );
        assert!(input.is_dragging());
        let (x1, _) = in_text(&tree, 1.0);
        let moved = input.moved(W, &mut tree, x1, y);
        assert_eq!(kinds(&moved), [(2, EventKind::SelectionChange)]);
        assert_eq!(moved[0].selection_start, Some(0));
        assert_eq!(moved[0].selection_end, Some(11));
        assert_eq!((moved[0].x, moved[0].y), (x1, y));
        let up = input.button(
            W,
            &mut tree,
            false,
            PointerButton::Primary,
            t0 + Duration::from_millis(900),
        );
        assert_eq!(
            kinds(&up),
            [(1, EventKind::PointerUp), (1, EventKind::Click)]
        );
        assert!(!input.is_dragging());
        assert_eq!(tree.selection(), Some((2, 0, 11)));
    }

    #[test]
    fn drag_over_another_button() {
        let mut tree = tree();
        let mut input = PointerInput::default();
        let (x, y) = in_text(&tree, 0.5);
        input.moved(W, &mut tree, x, y);
        input.button(W, &mut tree, true, PointerButton::Primary, Instant::now());
        let below = tree.layout_rect(4).unwrap();
        let over = (below.x + 10.0, below.y + 10.0);
        let moved = input.moved(W, &mut tree, over.0, over.1);
        assert!(
            moved.iter().all(|e| e.kind == EventKind::SelectionChange),
            "{moved:?}"
        );
        assert_eq!(input.hovered, None);
    }

    #[test]
    fn drag_ends_over_another_button() {
        let mut tree = tree();
        let mut input = PointerInput::default();
        let (x, y) = in_text(&tree, 0.5);
        input.moved(W, &mut tree, x, y);
        input.button(W, &mut tree, true, PointerButton::Primary, Instant::now());
        let below = tree.layout_rect(4).unwrap();
        input.moved(W, &mut tree, below.x + 10.0, below.y + 10.0);
        let up = input.button(W, &mut tree, false, PointerButton::Primary, Instant::now());
        assert_eq!(kinds(&up).last(), Some(&(4, EventKind::PointerEnter)));
        assert_eq!(input.hovered, Some(4));
    }

    #[test]
    fn double_click_selects_a_word() {
        let mut tree = tree();
        let mut input = PointerInput::default();
        let t0 = Instant::now();
        let (x, y) = in_text(&tree, 0.8);
        input.moved(W, &mut tree, x, y);
        for t in [t0, t0 + Duration::from_millis(200)] {
            input.button(W, &mut tree, true, PointerButton::Primary, t);
            input.button(W, &mut tree, false, PointerButton::Primary, t);
        }
        assert_eq!(tree.selection(), Some((2, 6, 11)));
    }

    #[test]
    fn slow_second_click() {
        let mut tree = tree();
        let mut input = PointerInput::default();
        let t0 = Instant::now();
        let (x, y) = in_text(&tree, 0.8);
        input.moved(W, &mut tree, x, y);
        for t in [t0, t0 + Duration::from_millis(800)] {
            input.button(W, &mut tree, true, PointerButton::Primary, t);
            input.button(W, &mut tree, false, PointerButton::Primary, t);
        }
        let (_, start, end) = tree.selection().unwrap();
        assert_eq!(start, end, "a collapsed selection, not the word");
    }

    #[test]
    fn far_second_click_is_not_a_double_click() {
        let mut tree = tree();
        let mut input = PointerInput::default();
        let t0 = Instant::now();
        let (x, y) = in_text(&tree, 0.8);
        input.moved(W, &mut tree, x, y);
        input.button(W, &mut tree, true, PointerButton::Primary, t0);
        input.button(W, &mut tree, false, PointerButton::Primary, t0);
        input.moved(W, &mut tree, x + 10.0, y);
        input.button(W, &mut tree, true, PointerButton::Primary, t0);
        let (_, start, end) = tree.selection().unwrap();
        assert_eq!(start, end);
    }

    #[test]
    fn shift_press_extends() {
        let mut tree = tree();
        let mut input = PointerInput::default();
        let t0 = Instant::now();
        let (x0, y) = in_text(&tree, 0.0);
        input.moved(W, &mut tree, x0, y);
        input.button(W, &mut tree, true, PointerButton::Primary, t0);
        input.button(W, &mut tree, false, PointerButton::Primary, t0);
        input.set_shift(true);
        // Just inside the right edge: the press must hit the paragraph.
        let (x1, _) = in_text(&tree, 0.99);
        input.moved(W, &mut tree, x1, y);
        input.button(
            W,
            &mut tree,
            true,
            PointerButton::Primary,
            t0 + Duration::from_secs(1),
        );
        assert_eq!(tree.selection(), Some((2, 0, 11)));
    }

    #[test]
    fn press_outside_clears() {
        let mut tree = tree();
        let mut input = PointerInput::default();
        let (x, y) = in_text(&tree, 0.5);
        input.moved(W, &mut tree, x, y);
        input.button(W, &mut tree, true, PointerButton::Primary, Instant::now());
        input.button(W, &mut tree, false, PointerButton::Primary, Instant::now());
        let below = tree.layout_rect(4).unwrap();
        input.moved(W, &mut tree, below.x + 10.0, below.y + 10.0);
        let events = input.button(
            W,
            &mut tree,
            true,
            PointerButton::Primary,
            Instant::now() + Duration::from_secs(1),
        );
        assert_eq!(tree.selection(), None);
        let cleared = events
            .iter()
            .find(|e| e.kind == EventKind::SelectionChange)
            .expect("a selectionChange for the cleared paragraph");
        assert_eq!(
            (cleared.selection_start, cleared.selection_end),
            (None, None)
        );
    }

    #[test]
    fn leaving_the_window_ends_the_drag() {
        let mut tree = tree();
        let mut input = PointerInput::default();
        let (x, y) = in_text(&tree, 0.5);
        input.moved(W, &mut tree, x, y);
        input.button(W, &mut tree, true, PointerButton::Primary, Instant::now());
        input.left(W);
        assert!(!input.is_dragging());
    }
}
