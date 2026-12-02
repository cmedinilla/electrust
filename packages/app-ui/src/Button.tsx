import { useState } from "react";
import type { Color } from "@electrust/react-renderer";

import { theme } from "./theme.ts";

interface ButtonProps {
  label: string;
  onPress: () => void;
  color?: Color;
  hoverColor?: Color;
  pressedColor?: Color;
}

/** A pressable box. Hover/pressed states exercise pointer events end to end. */
export function Button({
  label,
  onPress,
  color = theme.accent,
  hoverColor = theme.accentHover,
  pressedColor = theme.accentPressed,
}: ButtonProps) {
  const [hovered, setHovered] = useState(false);
  const [pressed, setPressed] = useState(false);

  return (
    <box
      testID={`button:${label}`}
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
        alignItems: "center",
        justifyContent: "center",
        minWidth: 120,
      }}
    >
      <text style={{ color: "#ffffff", fontSize: 15 }}>{label}</text>
    </box>
  );
}
