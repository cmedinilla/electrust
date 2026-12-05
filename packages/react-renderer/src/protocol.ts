/**
 * TypeScript mirror of `crates/core-protocol`. Keep both sides in sync:
 * the Rust unit tests in `core-protocol` pin the exact wire format.
 */

/** Node ids are unique across windows. */
export type NodeId = number;

/** Id of each window's implicit native root container (its content area). */
export const ROOT_NODE_ID: NodeId = 0;

/** Window ids are allocated by JS; `0` is the main window, opened natively at startup. */
export type WindowId = number;

export const MAIN_WINDOW_ID: WindowId = 0;

/** Options of a window opened from JS. Defaults: "Electrust", 800x600 logical px. */
export interface WindowOptions {
  title?: string;
  /** Positive logical pixels. */
  width?: number;
  height?: number;
}

/** Native -> JS window-level event. `closed`: the native side closed the window. */
export interface WindowEvent {
  window: WindowId;
  kind: "closed";
}

export type NodeKind = "box" | "text" | "rawText";

export type EventKind =
  | "click"
  | "pointerDown"
  | "pointerUp"
  | "pointerEnter"
  | "pointerLeave"
  | "scroll";

/** `100` (logical px), `"50%"` or `"auto"`. */
export type Dimension = number | `${number}%` | "auto";

/** A single number for all edges, or per edge. */
export type Edges = number | { top?: number; right?: number; bottom?: number; left?: number };

/** `#rgb`, `#rrggbb` or `#rrggbbaa`. */
export type Color = `#${string}`;

/** A grid track size; `{ min, max }` is `minmax()` (`min` cannot be `fr`). */
export type GridTrack =
  | number
  | `${number}%`
  | `${number}fr`
  | "auto"
  | "min-content"
  | "max-content"
  | { min: GridTrackSize; max: GridTrack };
type GridTrackSize = Exclude<GridTrack, `${number}fr` | { min: unknown; max: unknown }>;

/**
 * A line number (`2`, or `-1` for the last explicit line), meaning the start line, or a
 * range. Lines are 1-based and never 0; `span` is at least 1.
 */
export type GridLine = number | { start?: number; end?: number; span?: number };

export interface Style {
  // Layout (Taffy)
  /**
   * `"none"` removes the node and its subtree from layout, paint and hit-testing;
   * `"grid"` lays a box's children out with the `grid*` properties.
   */
  display?: "flex" | "grid" | "none";
  /**
   * `"absolute"` takes the node out of its parent's flow and places it against the
   * parent's padding box with the offsets (the parent is always the containing block,
   * as in React Native). `"relative"` (default) shifts it from its flow position without
   * moving its siblings.
   */
  position?: "relative" | "absolute";
  top?: Dimension;
  right?: Dimension;
  bottom?: Dimension;
  left?: Dimension;
  /** All four offsets, or some of them; `top`/`right`/`bottom`/`left` override it. */
  inset?: Dimension | { top?: Dimension; right?: Dimension; bottom?: Dimension; left?: Dimension };
  /**
   * Integer paint and hit-test order among siblings only (default 0; ties keep tree
   * order). It never lifts a node above its parent's siblings, and has no effect on
   * nested `<text>` spans, which are part of their paragraph.
   */
  zIndex?: number;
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
  /** Gap on both axes; `rowGap`/`columnGap` override it per axis (flex and grid). */
  gap?: number;
  rowGap?: number;
  columnGap?: number;
  /**
   * Track lists, built in JS (`Array(3).fill("1fr")` instead of `repeat()`). Hoist
   * constant arrays out of render: style is compared shallowly, so a new array on every
   * render resends the node's props.
   */
  gridTemplateColumns?: GridTrack[];
  gridTemplateRows?: GridTrack[];
  /** Size of implicit rows, cycled; `auto` when unset. */
  gridAutoRows?: GridTrack[];
  gridColumn?: GridLine;
  gridRow?: GridLine;
  padding?: Edges;
  margin?: Edges;
  // Paint (Vello)
  backgroundColor?: Color;
  borderRadius?: number;
  borderWidth?: number;
  borderColor?: Color;
  opacity?: number;
  /**
   * Clips children (and a paragraph's glyphs) to the padding box. `scroll` also moves
   * the content by a scroll offset owned by the native side (wheel input, `scrollTo`).
   */
  overflow?: "visible" | "hidden" | "scroll";
  // Text (shaped by the native text engine)
  color?: Color;
  fontSize?: number;
  /** Comma-separated family list; generics: system-ui, sans-serif, serif, monospace. */
  fontFamily?: string;
  /** 1..1000, "normal" (400) or "bold" (700). */
  fontWeight?: FontWeight;
  fontStyle?: "normal" | "italic";
  /** Absolute line height in logical px (React Native semantics, not a multiplier). */
  lineHeight?: number;
  /** Extra advance between characters in logical px (may be negative). */
  letterSpacing?: number;
  /** Paragraph-level: only read on the outermost `<text>`. */
  textAlign?: "start" | "end" | "left" | "right" | "center";
}

export type FontWeight = number | "normal" | "bold";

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
  | { op: "setText"; id: NodeId; text: string }
  /** Clamped to the container's range after the next layout; a missing axis keeps its offset. */
  | { op: "scrollTo"; id: NodeId; x?: number; y?: number };

export type PointerButton = "primary" | "secondary" | "auxiliary";

/** Native -> JS event, already hit-tested by the UI engine. */
export interface UiEvent {
  /** The window the input happened in. */
  window: WindowId;
  target: NodeId;
  kind: EventKind;
  x: number;
  y: number;
  button?: PointerButton;
  /** The target's new scroll offset, on `scroll` events only. */
  scrollX?: number;
  scrollY?: number;
}
