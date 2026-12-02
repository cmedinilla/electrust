import { useState } from "react";

import { Button } from "./Button.tsx";
import { theme } from "./theme.ts";

const MAX = 20;

/**
 * Demo of the full loop:
 * native click -> hit-test (Taffy rects) -> V8 handler -> setState -> reconcile ->
 * one batched op -> scene tree -> layout -> Vello frame.
 *
 * Until glyph rendering lands (Phase 3) text shows as placeholder bars, so the count
 * is also rendered as a progress bar and a row of dots.
 */
export function App() {
  const [count, setCount] = useState(0);
  const progress = Math.min(count, MAX) / MAX;

  return (
    <box
      style={{
        width: "100%",
        height: "100%",
        alignItems: "center",
        justifyContent: "center",
        padding: 24,
      }}
    >
      <box
        testID="card"
        style={{
          width: 420,
          padding: 24,
          gap: 18,
          borderRadius: 16,
          backgroundColor: theme.surface,
          borderWidth: 1,
          borderColor: theme.border,
        }}
      >
        <text style={{ fontSize: 22, color: theme.text }}>Electrust counter</text>
        <text style={{ fontSize: 14, color: theme.muted }}>Clicks: {count}</text>

        <box
          testID="progress-track"
          style={{ height: 12, borderRadius: 6, backgroundColor: theme.track }}
        >
          <box
            testID="progress-fill"
            style={{
              width: `${progress * 100}%`,
              height: "100%",
              borderRadius: 6,
              backgroundColor: theme.accent,
            }}
          />
        </box>

        <box style={{ flexDirection: "row", gap: 6, minHeight: 10 }}>
          {Array.from({ length: Math.min(count, MAX) }, (_, i) => (
            <box
              key={i}
              style={{ width: 10, height: 10, borderRadius: 5, backgroundColor: theme.accent }}
            />
          ))}
        </box>

        <box style={{ flexDirection: "row", gap: 12, justifyContent: "flex-end" }}>
          <Button
            label="Reset"
            color={theme.danger}
            hoverColor={theme.dangerHover}
            pressedColor={theme.dangerHover}
            onPress={() => setCount(0)}
          />
          <Button label="Increment" onPress={() => setCount((c) => c + 1)} />
        </box>
      </box>
    </box>
  );
}
