import { useState } from "react";

import { Button } from "./Button.tsx";
import { openDetails } from "./Details.tsx";
import { ScrollList } from "./ScrollList.tsx";
import { setCount, useCount } from "./store.ts";
import { cardShadow, theme } from "./theme.ts";

const MAX = 20;

/**
 * Demo of the full loop:
 * native click -> hit-test (Taffy rects) -> V8 handler -> setState -> reconcile ->
 * one batched op -> scene tree -> layout -> Vello frame.
 * "Details" opens a second window (its own React root) that shows the same count.
 * "Hide dots" takes the dots row out of layout with `display: "none"`, so the card
 * shrinks and the rows below it move up. The list below scrolls natively.
 *
 * Until glyph rendering lands (Phase 3) text shows as placeholder bars, so the count
 * is also rendered as a progress bar and a row of dots.
 */
export function App() {
  const count = useCount();
  const progress = Math.min(count, MAX) / MAX;
  const [dotsVisible, setDotsVisible] = useState(true);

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
          width: 460,
          padding: 24,
          gap: 18,
          borderRadius: 16,
          backgroundColor: theme.surface,
          borderWidth: 1,
          borderColor: theme.border,
          boxShadow: cardShadow,
        }}
      >
        <text style={{ fontSize: 22, fontFamily: "Inter, system-ui", fontWeight: 600, color: theme.text }}>
          Electrust counter
        </text>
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
              // Square on the right until the bar is full, so it reads as "in progress".
              borderRadius: progress < 1 ? { topLeft: 6, bottomLeft: 6 } : 6,
              backgroundColor: theme.accent,
              backgroundImage: `linear-gradient(to right, ${theme.accent}, ${theme.accentEnd})`,
            }}
          />
        </box>

        <box
          style={{ flexDirection: "row", alignItems: "center", justifyContent: "space-between" }}
        >
          <text style={{ fontSize: 14, color: theme.muted }}>Dots</text>
          <Button
            label={dotsVisible ? "Hide dots" : "Show dots"}
            testID="button:toggle-dots"
            onPress={() => setDotsVisible((visible) => !visible)}
          />
        </box>

        <box
          testID="dots"
          style={{
            display: dotsVisible ? "flex" : "none",
            flexDirection: "row",
            gap: 6,
            minHeight: 10,
          }}
        >
          {Array.from({ length: Math.min(count, MAX) }, (_, i) => (
            <box
              key={i}
              style={{ width: 10, height: 10, borderRadius: 5, backgroundColor: theme.accent }}
            />
          ))}
        </box>

        <ScrollList />

        <box style={{ flexDirection: "row", gap: 12, justifyContent: "flex-end" }}>
          <Button label="Details" onPress={openDetails} />
          <Button
            label="Reset"
            color={theme.danger}
            hoverColor={theme.dangerHover}
            pressedColor={theme.dangerHover}
            onPress={() => setCount(() => 0)}
          />
          <Button label="Increment" onPress={() => setCount((c) => c + 1)} />
        </box>
      </box>
    </box>
  );
}
