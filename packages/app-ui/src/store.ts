import { useSyncExternalStore } from "react";

/**
 * App state shared by every window. Each window is its own React root, so state that
 * several windows show lives outside React and each root subscribes to it.
 */
let count = 0;
const listeners = new Set<() => void>();

function subscribe(listener: () => void) {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

export function setCount(update: (count: number) => number) {
  count = update(count);
  for (const listener of listeners) listener();
}

export function useCount(): number {
  return useSyncExternalStore(subscribe, () => count);
}
