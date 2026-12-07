import type { Color } from "@electrust/react-renderer";

export const theme = {
  surface: "#ffffff",
  border: "#e3e6eb",
  text: "#1d2230",
  muted: "#8a91a3",
  accent: "#3b5bdb",
  accentEnd: "#15aabf",
  accentHover: "#2f4ac0",
  accentPressed: "#243b9e",
  track: "#edf0f5",
  danger: "#e03131",
  dangerHover: "#c92a2a",
} as const satisfies Record<string, Color>;

/** A tight contact shadow plus a soft ambient one. */
export const cardShadow = "0 1px 2px #1d22300f, 0 12px 32px -8px #1d223029";

