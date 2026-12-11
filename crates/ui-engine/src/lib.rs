//! # ui-engine
//!
//! Native, retained-mode representation of the UI produced by React.
//!
//! Responsibilities (and nothing else):
//! 1. Apply [`core_protocol::UiBatch`]es to a scene tree ([`SceneTree`]).
//! 2. Mirror that tree into a [`taffy::TaffyTree`] and compute layout.
//! 3. Answer spatial queries (hit-testing) against the computed layout.
//! 4. Encode the tree into a [`vello::Scene`] (pure CPU-side encoding; the actual GPU
//!    submission is owned by `app-shell`).
//!
//! It knows nothing about V8, windows or event loops.

#[cfg(feature = "bench-scenes")]
pub mod bench_scenes;
mod error;
mod gradient;
mod hit_test;
mod layout;
mod paint;
mod scene_tree;
mod selection;
mod shapes;
mod text;

pub use error::EngineError;
pub use layout::{LayoutRect, Viewport};
pub use scene_tree::{Node, SceneTree, ScrollChange};
pub use selection::SelectionChange;
pub use text::FontData;

pub use vello;

#[cfg(test)]
mod damage_tests;
#[cfg(test)]
mod decoration_tests;
#[cfg(test)]
mod font_tests;
#[cfg(test)]
mod grid_tests;
#[cfg(test)]
mod intl_text_tests;
#[cfg(test)]
mod paint_tests;
#[cfg(test)]
mod position_tests;
#[cfg(test)]
mod scroll_tests;
#[cfg(test)]
mod selection_tests;
#[cfg(test)]
mod text_cache_tests;
#[cfg(test)]
mod text_tests;
