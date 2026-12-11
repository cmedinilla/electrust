//! `electrust`: native desktop runtime for React apps without a WebView.
//!
//! Usage: `electrust [--headless [--render-png <dir>]] [path/to/app.js]` (default bundle:
//! `packages/app-ui/dist/app.js`, or `$ELECTRUST_BUNDLE`).
//!
//! Threading model (see ARCHITECTURE.md):
//! * **Main thread**: winit event loop, V8 isolate (`JsRuntime` is `!Send`), scene
//!   tree, layout and GPU submission. macOS requires windowing on the main thread,
//!   and keeping V8 here removes all cross-thread synchronisation from the hot path.
//! * **Tokio current-thread runtime**: entered on the main thread; it only drives
//!   deno_core's timers/async ops when the window loop yields to it.

mod app;
mod fonts;
mod gpu;
mod gpu_budget;
mod headless;
mod input;
mod offscreen;
mod scroll;
#[cfg(test)]
mod stress_tests;

use std::path::PathBuf;

use anyhow::Context;
use tracing_subscriber::EnvFilter;
use winit::event_loop::EventLoop;

use crate::app::App;
use crate::fonts::FontStore;

/// Default location of the Vite production bundle, relative to the repo root.
const DEFAULT_BUNDLE: &str = "packages/app-ui/dist/app.js";

fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("info,wgpu_core=warn,wgpu_hal=warn,naga=warn")),
        )
        .init();

    let mut args: Vec<_> = std::env::args_os().skip(1).collect();
    let headless = args
        .iter()
        .position(|a| a == "--headless")
        .map(|i| args.remove(i))
        .is_some();
    let render_png = match args.iter().position(|a| a == "--render-png") {
        Some(i) if i + 1 < args.len() => {
            args.remove(i);
            Some(PathBuf::from(args.remove(i)))
        }
        Some(_) => anyhow::bail!("--render-png needs an output directory"),
        None => None,
    };
    if render_png.is_some() && !headless {
        anyhow::bail!("--render-png is only supported together with --headless");
    }
    let bundle = args
        .into_iter()
        .next()
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("ELECTRUST_BUNDLE").map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from(DEFAULT_BUNDLE));

    let tokio = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .context("failed to build the tokio runtime")?;

    // deno_core/V8 schedule delayed tasks on Tokio: the isolate must be created (and
    // live) inside the runtime context. The guard lives until `main` returns.
    let _tokio_guard = tokio.enter();
    let mut runtime = js_runtime::UiRuntime::new();
    tokio
        .block_on(runtime.load_bundle_file(&bundle))
        .with_context(|| {
            format!(
                "could not start the JS app from {} (did you run `pnpm build`?)",
                bundle.display()
            )
        })?;
    tracing::info!("loaded JS bundle {}", bundle.display());
    let fonts = FontStore::new(FontStore::root_of(&bundle));

    if headless {
        return headless::run(&tokio, &mut runtime, fonts, render_png.as_deref());
    }

    let event_loop = EventLoop::new().context("failed to create the event loop")?;
    let mut app = App::new(tokio, runtime, fonts);
    event_loop.run_app(&mut app)?;
    app.into_result()
}
