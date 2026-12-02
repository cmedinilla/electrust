/**
 * TypeScript mirror of `crates/core-protocol`. Keep both sides in sync:
 * the Rust unit tests in `core-protocol` pin the exact wire format.
 */

export type NodeId = number;

/** Id of the implicit native root container (the window content area). */
export const ROOT_NODE_ID: NodeId = 0;

export type NodeKind = "box" | "text" | "rawText";

export type EventKind = "click" | "pointerDown" | "pointerUp" | "pointerEnter" | "pointerLeave";

/** `100` (logical px), `"50%"` or `"auto"`. */
export type Dimension = number | `${number}%` | "auto";

/** A single number for all edges, or per edge. */
export type Edges = number | { top?: number; right?: number; bottom?: number; left?: number };

/** `#rgb`, `#rrggbb` or `#rrggbbaa`. */
export type Color = `#${string}`;

export interface Style {
  // Layout (Taffy)
  width?: Dimension;
  height?: Dimension;
  minWidth?: Dimension;
  minHeight?: Dimension;
  flexDirection?: "row" | "column" | "row-reverse" | "column-reverse";
  flexGrow?: number;
  flexShrink?: number;
  alignItems?: "flex-start" | "flex-end" | "center" | "stretch" | "baseline";
  justifyContent?:
    | "flex-start"
    | "flex-end"
    | "center"
    | "space-between"
    | "space-around"
    | "space-evenly";
  gap?: number;
  padding?: Edges;
  margin?: Edges;
  // Paint (Vello)
  backgroundColor?: Color;
  borderRadius?: number;
  borderWidth?: number;
  borderColor?: Color;
  opacity?: number;
  // Text (parley, Phase 3)
  color?: Color;
  fontSize?: number;
}

/** The serializable part of a host node's props. */
export interface WireProps {
  style: Style;
  listeners: EventKind[];
  testId?: string;
}

export type UiCommand =
  | { op: "createNode"; id: NodeId; kind: NodeKind; props?: WireProps }
  | { op: "updateProps"; id: NodeId; props: WireProps }
  | { op: "appendChild"; parent: NodeId; child: NodeId }
  | { op: "insertBefore"; parent: NodeId; child: NodeId; before: NodeId }
  | { op: "removeChild"; parent: NodeId; child: NodeId }
  | { op: "setText"; id: NodeId; text: string };

export type PointerButton = "primary" | "secondary" | "auxiliary";

/** Native -> JS event, already hit-tested by the UI engine. */
export interface UiEvent {
  target: NodeId;
  kind: EventKind;
  x: number;
  y: number;
  button?: PointerButton;
}
