import { useState } from "react";
import type { Color } from "@electrust/react-renderer";

import { theme } from "./theme.ts";

interface ButtonProps {
  label: string;
  onPress: () => void;
  color?: Color;
  hoverColor?: Color;
  pressedColor?: Color;
  /** Stable id for tests when the label changes; defaults to `button:<label>`. */
  testID?: string;
}

/** A pressable box. Hover/pressed states exercise pointer events end to end. */
export function Button({
  label,
  onPress,
  color = theme.accent,
  hoverColor = theme.accentHover,
  pressedColor = theme.accentPressed,
  testID = `button:${label}`,
}: ButtonProps) {
  const [hovered, setHovered] = useState(false);
  const [pressed, setPressed] = useState(false);

  return (
    <box
      testID={testID}
      onClick={onPress}
      onPointerEnter={() => setHovered(true)}
      onPointerLeave={() => {
        setHovered(false);
        setPressed(false);
      }}
      onPointerDown={() => setPressed(true)}
      onPointerUp={() => setPressed(false)}
      style={{
        padding: { top: 10, bottom: 10, left: 18, right: 18 },
        borderRadius: 8,
        backgroundColor: pressed ? pressedColor : hovered ? hoverColor : color,
        // A soft top highlight over the flat color; pressed buttons sink in.
        backgroundImage: "linear-gradient(#ffffff26, #ffffff00)",
        boxShadow: pressed ? "inset 0 1px 3px #00000040" : "0 1px 2px #1d223033",
        alignItems: "center",
        justifyContent: "center",
        minWidth: 120,
      }}
    >
      <text style={{ color: "#ffffff", fontSize: 15 }}>{label}</text>
    </box>
  );
}
