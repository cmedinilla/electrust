//! Fonts shipped with the app (`registerFont` in JS): read relative to the bundle's
//! directory, registered on every window's tree, and kept for windows opened later.
//!
//! Loading problems are logged, never fatal: text then falls back as if the family were
//! not registered.

use std::path::{Path, PathBuf};
use std::time::Instant;

use core_protocol::FontFace;
use ui_engine::{FontData, SceneTree};

pub struct FontStore {
    /// Directory of the loaded bundle; every `src` is relative to it.
    assets_root: PathBuf,
    loaded: Vec<(FontData, FontFace)>,
}

impl FontStore {
    pub fn new(assets_root: PathBuf) -> Self {
        Self {
            assets_root,
            loaded: Vec::new(),
        }
    }

    /// The directory that contains `bundle` (`.` for a bare file name).
    pub fn root_of(bundle: &Path) -> PathBuf {
        match bundle.parent() {
            Some(dir) if !dir.as_os_str().is_empty() => dir.to_path_buf(),
            _ => PathBuf::from("."),
        }
    }

    pub fn resolve(&self, face: &FontFace) -> PathBuf {
        // `src` was validated by `core-protocol`: relative, `/`-separated, no `..`.
        self.assets_root.join(&face.src)
    }

    /// Reads `face.src` and registers it on every tree in `trees`. Returns whether the
    /// font was loaded; failures are logged with the family and the resolved path.
    pub fn register<'a>(
        &mut self,
        face: FontFace,
        trees: impl IntoIterator<Item = &'a mut SceneTree>,
    ) -> bool {
        let path = self.resolve(&face);
        let started = Instant::now();
        let bytes = match std::fs::read(&path) {
            Ok(bytes) => bytes,
            Err(err) => {
                tracing::error!(
                    "could not load font {:?} from {}: {err}",
                    face.family,
                    path.display()
                );
                return false;
            }
        };
        let data = FontData::new(bytes);
        for tree in trees {
            if let Err(err) = tree.register_font(&data, &face) {
                // Same bytes for every tree: if one rejects them, all do.
                tracing::error!("could not load font from {}: {err}", path.display());
                return false;
            }
        }
        tracing::debug!(
            "loaded font {:?} from {} ({} bytes) in {:?}",
            face.family,
            path.display(),
            data.len(),
            started.elapsed()
        );
        self.loaded.push((data, face));
        true
    }

    /// Registers every font loaded so far on a tree created after them.
    pub fn apply_to(&self, tree: &mut SceneTree) {
        for (data, face) in &self.loaded {
            if let Err(err) = tree.register_font(data, face) {
                tracing::error!("could not register font {:?}: {err}", face.family);
            }
        }
    }

    #[cfg(test)]
    fn len(&self) -> usize {
        self.loaded.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core_protocol::UiBatch;
    use ui_engine::Viewport;

    const FIXTURE: &[u8] = include_bytes!("../../ui-engine/testdata/fonts/InterSubset-Regular.ttf");
    const FAMILY: &str = "Electrust Test Family";

    /// A fresh directory under the system temp dir, removed on drop.
    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            let dir =
                std::env::temp_dir().join(format!("electrust-fonts-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(dir.join("fonts")).unwrap();
            Self(dir)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn face(src: &str) -> FontFace {
        FontFace {
            family: FAMILY.to_owned(),
            src: src.to_owned(),
            weight: None,
            style: None,
        }
    }

    /// Width of a paragraph that names the test family.
    fn label_width(tree: &mut SceneTree) -> f32 {
        let batch: UiBatch = serde_json::from_str(&format!(
            r#"[
            {{"op":"createNode","id":1,"kind":"text","props":{{"style":{{"fontFamily":"{FAMILY}"}}}}}},
            {{"op":"createNode","id":2,"kind":"rawText"}},
            {{"op":"setText","id":2,"text":"Hello world"}},
            {{"op":"appendChild","parent":1,"child":2}},
            {{"op":"appendChild","parent":0,"child":1}}
        ]"#
        ))
        .unwrap();
        assert!(tree.apply_batch(&batch).is_empty());
        tree.compute_layout(Viewport {
            width: 800.0,
            height: 600.0,
        })
        .unwrap();
        tree.paragraph(1).unwrap().width()
    }

    #[test]
    fn root_of_a_bundle() {
        assert_eq!(
            FontStore::root_of(Path::new("packages/app-ui/dist/app.js")),
            PathBuf::from("packages/app-ui/dist")
        );
        assert_eq!(FontStore::root_of(Path::new("app.js")), PathBuf::from("."));
    }

    #[test]
    fn src_resolves_next_to_the_bundle() {
        let store = FontStore::new(PathBuf::from("dist"));
        assert_eq!(
            store.resolve(&face("fonts/Inter.ttf")),
            Path::new("dist").join("fonts/Inter.ttf")
        );
    }

    #[test]
    fn font_next_to_the_bundle_reaches_every_tree_and_later_ones() {
        let dir = TempDir::new("ok");
        std::fs::write(dir.0.join("fonts/test.ttf"), FIXTURE).unwrap();
        let mut store = FontStore::new(dir.0.clone());
        let mut open = SceneTree::new();

        assert!(store.register(face("fonts/test.ttf"), [&mut open]));
        assert_eq!(store.len(), 1);

        let mut later = SceneTree::new();
        store.apply_to(&mut later);
        let mut without = SceneTree::new();
        let registered = label_width(&mut open);
        assert_eq!(label_width(&mut later), registered);
        assert_ne!(
            label_width(&mut without),
            registered,
            "a tree without the font falls back to another one"
        );
    }

    #[test]
    fn missing_file_is_not_fatal() {
        let dir = TempDir::new("missing");
        let mut store = FontStore::new(dir.0.clone());
        let mut tree = SceneTree::new();
        assert!(!store.register(face("fonts/missing.ttf"), [&mut tree]));
        assert_eq!(store.len(), 0);
        // The tree still lays out with fallback fonts.
        label_width(&mut tree);
    }

    #[test]
    fn file_that_is_not_a_font_is_not_fatal() {
        let dir = TempDir::new("invalid");
        std::fs::write(dir.0.join("fonts/notes.ttf"), "not a font").unwrap();
        let mut store = FontStore::new(dir.0.clone());
        let mut tree = SceneTree::new();
        assert!(!store.register(face("fonts/notes.ttf"), [&mut tree]));
        assert_eq!(store.len(), 0);
    }
}
