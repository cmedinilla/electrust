//! Scrolling glue shared by the windowed and headless paths: converting wheel input
//! into scroll deltas, and turning the engine's offset changes into `scroll` events.

use core_protocol::{EventKind, UiEvent, WindowId};
use ui_engine::SceneTree;
use winit::event::MouseScrollDelta;

/// Logical px scrolled per wheel line, like common browser defaults.
pub const LINE_HEIGHT: f32 = 40.0;

/// Converts a winit wheel delta into a scroll-offset delta in logical px.
///
/// winit reports how the *content* should move (positive = right/down, revealing what
/// is left/above), so the offset moves the opposite way. Pixel deltas are physical px.
pub fn wheel_delta(delta: MouseScrollDelta, scale_factor: f64) -> (f32, f32) {
    match delta {
        MouseScrollDelta::LineDelta(x, y) => (-x * LINE_HEIGHT, -y * LINE_HEIGHT),
        MouseScrollDelta::PixelDelta(p) => {
            ((-p.x / scale_factor) as f32, (-p.y / scale_factor) as f32)
        }
    }
}

/// Drains `tree`'s scroll offset changes into `scroll` events for the containers that
/// listen for them. `pointer` is the pointer position when input caused the changes;
/// otherwise events carry (0, 0).
pub fn scroll_events(
    window: WindowId,
    tree: &mut SceneTree,
    pointer: Option<(f32, f32)>,
) -> Vec<UiEvent> {
    let (x, y) = pointer.unwrap_or_default();
    tree.take_scroll_changes()
        .into_iter()
        .filter(|change| {
            tree.node(change.id)
                .is_some_and(|n| n.props.listeners.contains(&EventKind::Scroll))
        })
        .map(|change| UiEvent {
            window,
            target: change.id,
            kind: EventKind::Scroll,
            x,
            y,
            button: None,
            scroll_x: Some(change.x),
            scroll_y: Some(change.y),
            selection_start: None,
            selection_end: None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use core_protocol::UiBatch;
    use ui_engine::Viewport;
    use winit::dpi::PhysicalPosition;

    use super::*;

    #[test]
    fn line_deltas_scroll_forty_px_per_line() {
        // One line "down" on a mouse wheel: winit reports the content moving up (-1).
        assert_eq!(
            wheel_delta(MouseScrollDelta::LineDelta(0.0, -1.0), 2.0),
            (0.0, 40.0)
        );
        assert_eq!(
            wheel_delta(MouseScrollDelta::LineDelta(0.5, 2.0), 1.0),
            (-20.0, -80.0)
        );
    }

    #[test]
    fn pixel_deltas_are_converted_to_logical_px() {
        let delta = MouseScrollDelta::PixelDelta(PhysicalPosition::new(10.0, -60.0));
        assert_eq!(wheel_delta(delta, 2.0), (-5.0, 30.0));
        assert_eq!(wheel_delta(delta, 1.0), (-10.0, 60.0));
    }

    #[test]
    fn only_listening_containers_get_events() {
        let mut tree = SceneTree::new();
        let batch: UiBatch = serde_json::from_str(
            r#"[
            {"op":"createNode","id":1,"kind":"box","props":{"style":{"height":50,"overflow":"scroll"},"listeners":["scroll"]}},
            {"op":"createNode","id":2,"kind":"box","props":{"style":{"height":50,"overflow":"scroll"}}},
            {"op":"createNode","id":3,"kind":"box","props":{"style":{"height":200}}},
            {"op":"createNode","id":4,"kind":"box","props":{"style":{"height":200}}},
            {"op":"appendChild","parent":1,"child":3},
            {"op":"appendChild","parent":2,"child":4},
            {"op":"appendChild","parent":0,"child":1},
            {"op":"appendChild","parent":0,"child":2},
            {"op":"scrollTo","id":1,"y":120},
            {"op":"scrollTo","id":2,"y":120}
        ]"#,
        )
        .unwrap();
        assert!(tree.apply_batch(&batch).is_empty());
        let viewport = Viewport {
            width: 100.0,
            height: 100.0,
        };
        tree.compute_layout(viewport).unwrap();

        let events = scroll_events(3, &mut tree, None);
        assert_eq!(
            events,
            vec![UiEvent {
                window: 3,
                target: 1,
                kind: EventKind::Scroll,
                x: 0.0,
                y: 0.0,
                button: None,
                scroll_x: Some(0.0),
                scroll_y: Some(120.0),
                selection_start: None,
                selection_end: None,
            }]
        );
        // Drained: nothing is reported twice.
        assert!(scroll_events(3, &mut tree, None).is_empty());

        // Input: the event carries the pointer position.
        assert_eq!(tree.scroll_by(10.0, 10.0, 0.0, -20.0), Some(1));
        tree.compute_layout(viewport).unwrap();
        let events = scroll_events(3, &mut tree, Some((10.0, 10.0)));
        assert_eq!(
            events
                .iter()
                .map(|e| (e.x, e.y, e.scroll_y))
                .collect::<Vec<_>>(),
            vec![(10.0, 10.0, Some(100.0))]
        );
    }
}
