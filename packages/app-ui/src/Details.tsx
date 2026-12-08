import { useEffect } from "react";
import { createRoot } from "@electrust/react-renderer";

import { useCount } from "./store.ts";
import { theme } from "./theme.ts";

let open = false;

/** Opens the details window, unless it is already open. */
export function openDetails() {
  if (open) return;
  open = true;
  createRoot({ window: { title: "Details", width: 320, height: 200 } }).render(<Details />);
}

/** A second window showing the same count as the main one. */
function Details() {
  const count = useCount();
  // The root unmounts when the user closes the window: allow opening it again.
  useEffect(
    () => () => {
      open = false;
    },
    [],
  );

  return (
    <box
      style={{
        width: "100%",
        height: "100%",
        alignItems: "center",
        justifyContent: "center",
        gap: 8,
      }}
    >
      <text style={{ fontSize: 14, color: theme.muted }}>Shared with the main window</text>
      <text
        testID="details-count"
        style={{ fontSize: 32, color: theme.text, userSelect: "text" }}
        onSelectionChange={(e) => console.log(`count selection: ${e.selectionStart}..${e.selectionEnd}`)}
      >
        {count}
      </text>
      {/* Mixed scripts: bidi (Arabic), Han glyphs picked for Japanese, and a color emoji. */}
      <text style={{ fontSize: 14, color: theme.muted }}>
        Hello <text style={{ fontWeight: "bold" }}>مرحبا</text>{" "}
        <text style={{ lang: "ja" }}>日本語</text> 👋
      </text>
    </box>
  );
}
