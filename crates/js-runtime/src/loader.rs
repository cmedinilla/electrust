//! Module loader for the app bundle.
//!
//! The bundle is one self-contained ES module that is handed to V8 as code, so this
//! loader never loads modules: `resolve`/`load` behave like deno_core's
//! `NoopModuleLoader` and an accidental `import` fails loudly. Its only job is the I/O
//! deno_core's `SourceMapper` needs to map stack traces: reading the external map that
//! the bundle's `//# sourceMappingURL=` points at, and telling whether an original
//! source still exists (otherwise frames keep the bundle's file name).

use std::borrow::Cow;
use std::path::PathBuf;

use deno_core::{
    ModuleLoadOptions, ModuleLoadReferrer, ModuleLoadResponse, ModuleLoader, ModuleResolveResponse,
    ModuleSpecifier, NoopModuleLoader, ResolutionKind,
};

pub(crate) struct BundleLoader;

/// Local path of a `file:` URL; `None` for every other scheme (data, http, ...).
fn file_path(url: &str) -> Option<PathBuf> {
    let url = ModuleSpecifier::parse(url).ok()?;
    if url.scheme() != "file" {
        return None;
    }
    url.to_file_path().ok()
}

impl ModuleLoader for BundleLoader {
    fn resolve(
        &self,
        specifier: &str,
        referrer: &str,
        kind: ResolutionKind,
    ) -> ModuleResolveResponse {
        NoopModuleLoader.resolve(specifier, referrer, kind)
    }

    fn load(
        &self,
        module_specifier: &ModuleSpecifier,
        maybe_referrer: Option<&ModuleLoadReferrer>,
        options: ModuleLoadOptions,
    ) -> ModuleLoadResponse {
        NoopModuleLoader.load(module_specifier, maybe_referrer, options)
    }

    /// A missing or unreadable map is not an error: frames just stay in the bundle.
    fn load_external_source_map(&self, source_map_url: &str) -> Option<Cow<'_, [u8]>> {
        let path = file_path(source_map_url)?;
        match std::fs::read(&path) {
            Ok(bytes) => Some(Cow::Owned(bytes)),
            Err(e) => {
                tracing::debug!("no source map at {}: {e}", path.display());
                None
            }
        }
    }

    fn source_map_source_exists(&self, source_url: &str) -> Option<bool> {
        file_path(source_url).map(|path| path.is_file())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file_url(path: &std::path::Path) -> String {
        ModuleSpecifier::from_file_path(path).unwrap().to_string()
    }

    #[test]
    fn reads_file_maps_and_ignores_everything_else() {
        let dir = std::env::temp_dir().join(format!("electrust-loader-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let map = dir.join("app.js.map");
        std::fs::write(&map, b"{\"version\":3}").unwrap();

        let loader = BundleLoader;
        assert_eq!(
            loader.load_external_source_map(&file_url(&map)).as_deref(),
            Some(&b"{\"version\":3}"[..])
        );
        assert_eq!(
            loader.load_external_source_map(&file_url(&dir.join("missing.map"))),
            None
        );
        assert_eq!(loader.load_external_source_map(&file_url(&dir)), None);
        assert_eq!(
            loader.load_external_source_map("https://example.com/app.js.map"),
            None
        );

        assert_eq!(loader.source_map_source_exists(&file_url(&map)), Some(true));
        assert_eq!(
            loader.source_map_source_exists(&file_url(&dir)),
            Some(false)
        );
        assert_eq!(
            loader.source_map_source_exists(&file_url(&dir.join("missing.ts"))),
            Some(false)
        );
        assert_eq!(
            loader.source_map_source_exists("https://example.com/App.tsx"),
            None
        );

        std::fs::remove_dir_all(&dir).unwrap();
    }
}
