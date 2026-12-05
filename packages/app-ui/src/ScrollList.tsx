import { useRef, useState } from "react";
import { scrollTo } from "@electrust/react-renderer";

import { Button } from "./Button.tsx";
import { theme } from "./theme.ts";

const ROWS = Array.from({ length: 12 }, (_, i) => i + 1);

/**
 * A scroll container: the wheel scrolls it natively, `onScroll` reports the offset back
 * to React, and "Top" scrolls it with the imperative `scrollTo`.
 */
export function ScrollList() {
  const list = useRef<unknown>(null);
  const [offset, setOffset] = useState(0);

  return (
    <box style={{ gap: 8 }}>
      <box style={{ flexDirection: "row", alignItems: "center", justifyContent: "space-between" }}>
        <text testID="scroll-offset" style={{ fontSize: 14, color: theme.muted }}>
          {`Scrolled: ${Math.round(offset)} px`}
        </text>
        <Button label="Top" onPress={() => scrollTo(list.current, { y: 0 })} />
      </box>
      <box
        testID="scroll-list"
        ref={list}
        onScroll={(event) => setOffset(event.scrollY ?? 0)}
        style={{
          height: 120,
          overflow: "scroll",
          borderRadius: 8,
          borderWidth: 1,
          borderColor: theme.border,
        }}
      >
        {ROWS.map((row) => (
          <box
            key={row}
            style={{
              height: 32,
              justifyContent: "center",
              padding: { top: 0, bottom: 0, left: 12, right: 12 },
              backgroundColor: row % 2 === 0 ? theme.track : theme.surface,
            }}
          >
            <text style={{ fontSize: 14, color: theme.text }}>{`Row ${row}`}</text>
          </box>
        ))}
      </box>
    </box>
  );
}
