// Electrust runtime bootstrap. Evaluated once, before the app bundle.
// NOTE: deno_core requires extension sources to be 7-bit ASCII.
//
// deno_core is a bare V8 runtime: no DOM, no `console`, no `setTimeout`. This file
// provides the minimum web-ish surface React (and its scheduler) need, plus the
// native <-> JS event bridge. Keep it tiny: everything here is on the startup path.

import { core } from "ext:core/mod.js";

const { op_electrust_log } = core.ops;

// ---- console ---------------------------------------------------------------
function format(args) {
  return args
    .map((a) => {
      if (typeof a === "string") return a;
      if (a instanceof Error) return `${a.name}: ${a.message}\n${a.stack ?? ""}`;
      try {
        return JSON.stringify(a);
      } catch {
        return String(a);
      }
    })
    .join(" ");
}
const log = (level) => (...args) => op_electrust_log(level, format(args));
globalThis.console = {
  debug: log(0),
  log: log(1),
  info: log(1),
  warn: log(2),
  error: log(3),
  trace: log(0),
};

// ---- timers (backed by deno_core's native timer wheel) ---------------------
globalThis.setTimeout = (cb, ms = 0, ...args) =>
  core.createTimer(() => cb(...args), ms, undefined, false, true);
globalThis.setInterval = (cb, ms = 0, ...args) =>
  core.createTimer(() => cb(...args), ms, undefined, true, true);
globalThis.clearTimeout = (timer) => timer && core.cancelTimer(timer);
globalThis.clearInterval = globalThis.clearTimeout;

// ---- performance.now (used by React's scheduler) ---------------------------
const origin = Date.now();
globalThis.performance ??= { now: () => Date.now() - origin };

// ---- native -> JS event bridge ----------------------------------------------
const listeners = new Set();
const windowListeners = new Set();
function subscribe(set, listener) {
  set.add(listener);
  return () => set.delete(listener);
}
function notify(set, event) {
  for (const listener of set) {
    try {
      listener(event);
    } catch (err) {
      console.error("[electrust] event listener threw:", err);
    }
  }
}
globalThis.__electrust = Object.freeze({
  version: "0.1.0",
  /** Subscribe to native UI events. Returns an unsubscribe function. */
  onEvent: (listener) => subscribe(listeners, listener),
  /** Subscribe to window events ({ window, kind: "closed" }). Returns an unsubscribe function. */
  onWindowEvent: (listener) => subscribe(windowListeners, listener),
  /** Called by Rust (`UiRuntime::dispatch_event`). */
  dispatchEvent: (event) => notify(listeners, event),
  /** Called by Rust (`UiRuntime::dispatch_window_event`). */
  dispatchWindowEvent: (event) => notify(windowListeners, event),
});
