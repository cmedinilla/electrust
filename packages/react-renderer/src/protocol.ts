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

/**
 * A font file shipped with the app (an `@font-face` equivalent), registered app-wide.
 * `src` is relative to the bundle's directory (`dist/`): `/`-separated, no `..`, not
 * absolute. Supported formats: `.ttf`, `.otf`, `.ttc`.
 */
export interface FontFace {
  /** The name `fontFamily` matches. Must not be empty. */
  family: string;
  src: string;
  /** Overrides the weight read from the file. */
  weight?: FontWeight;
  /** Overrides the style read from the file. */
  style?: "normal" | "italic";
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
  | "scroll"
  | "selectionChange";

/** `100` (logical px), `"50%"` or `"auto"`. */
export type Dimension = number | `${number}%` | "auto";

/** A single number for all edges, or per edge. */
export type Edges = number | { top?: number; right?: number; bottom?: number; left?: number };

/** `#rgb`, `#rgba`, `#rrggbb` or `#rrggbbaa`. */
export type Color = `#${string}`;

/** A number for all four corners, or per corner (missing corners are 0). */
export type CornerRadii =
  | number
  | { topLeft?: number; topRight?: number; bottomRight?: number; bottomLeft?: number };

/** A length in logical px (number or `"<n>px"`) or a percentage. */
export type LengthPercentage = number | `${number}px` | `${number}%`;

/**
 * One box shadow; lengths in logical px, `blur` >= 0. Without `color` the node's text
 * `color` is used. Blurred shadows on boxes with different corner radii use their mean.
 */
export interface BoxShadow {
  offsetX?: number;
  offsetY?: number;
  blur?: number;
  spread?: number;
  color?: Color;
  inset?: boolean;
}

/**
 * A shadow object, a CSS string (`"0 2px 8px #0003, inset 0 1px #fff"`, hex colors and
 * px lengths only; `"none"`), or a list of either. The first shadow is on top.
 */
export type BoxShadowValue = BoxShadow | string | (BoxShadow | string)[];

/** A color, or a color at a position along the gradient line. */
export type GradientStop = Color | { color: Color; position?: LengthPercentage };

export type GradientSide = "top" | "right" | "bottom" | "left";

/** `"top"`, `"right"`, `"top right"`, `"right top"`, ... */
export type GradientDirection =
  | GradientSide
  | `${"top" | "bottom"} ${"left" | "right"}`
  | `${"left" | "right"} ${"top" | "bottom"}`;

/** `angle` (degrees, 0 = up, 90 = right) or `to`, not both; default `to: "bottom"`. */
export type LinearGradient = {
  type: "linear";
  stops: GradientStop[];
} & ({ angle?: number; to?: never } | { angle?: never; to?: GradientDirection });

export interface RadialGradient {
  type: "radial";
  /** Default `"ellipse"`. */
  shape?: "ellipse" | "circle";
  /** Default `"farthest-corner"`. */
  size?: "closest-side" | "closest-corner" | "farthest-side" | "farthest-corner";
  /** Default `50%` on each axis. */
  center?: { x?: LengthPercentage; y?: LengthPercentage };
  stops: GradientStop[];
}

/**
 * At least two stops. Laid out in the node's border box. CSS strings accept hex colors,
 * px/% positions, angles (`deg`, `rad`, `grad`, `turn`), `to <side or corner>`, and for
 * radial gradients a shape, a size keyword and `at <position>`.
 */
export type Gradient =
  | LinearGradient
  | RadialGradient
  | `linear-gradient(${string})`
  | `radial-gradient(${string})`;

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
   * Track lists, built in JS (`Array(3).fill("1fr")` instead of `repeat()`).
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
  /** Painted over `backgroundColor`. */
  backgroundImage?: Gradient | "none";
  /** Shorthand for the corner radii; the `border*Radius` longhands override it. */
  borderRadius?: CornerRadii;
  borderTopLeftRadius?: number;
  borderTopRightRadius?: number;
  borderBottomRightRadius?: number;
  borderBottomLeftRadius?: number;
  borderWidth?: number;
  borderColor?: Color | Gradient;
  boxShadow?: BoxShadowValue;
  opacity?: number;
  /**
   * Clips children (and a paragraph's glyphs) to the padding box. `scroll` also moves
   * the content by a scroll offset owned by the native side (wheel input, `scrollTo`).
   */
  overflow?: "visible" | "hidden" | "scroll";
  // Text (shaped by the native text engine)
  color?: Color;
  fontSize?: number;
  /**
   * Comma-separated family list; generics: system-ui, sans-serif, serif, monospace, emoji.
   * Emoji fall back to the system emoji font after the listed families.
   */
  fontFamily?: string;
  /** 1..1000, "normal" (400) or "bold" (700). */
  fontWeight?: FontWeight;
  fontStyle?: "normal" | "italic";
  /** Absolute line height in logical px (React Native semantics, not a multiplier). */
  lineHeight?: number;
  /** Extra advance between characters in logical px (may be negative). */
  letterSpacing?: number;
  /**
   * Paragraph-level: only read on the outermost `<text>`. `start`/`end` follow the
   * paragraph's base direction; `left`/`right` do not.
   */
  textAlign?: "start" | "end" | "left" | "right" | "center";
  /**
   * Paragraph base direction, inherited and read on the outermost `<text>`. `"auto"`
   * (default) uses the first strong character.
   */
  direction?: "ltr" | "rtl" | "auto";
  /**
   * BCP 47 language tag (`"ja"`, `"zh-Hant"`, `"ar"`), inherited per span. Picks
   * language-specific fonts and glyph forms. Malformed tags fail the whole command.
   */
  lang?: string;
  /**
   * `"text"` makes a paragraph selectable with the pointer. Inherited and read on the
   * outermost `<text>`; default `"none"`.
   */
  userSelect?: "none" | "text";
  /** Selection highlight color, inherited. Default `#3390ff66`. */
  selectionColor?: Color;
  /** Caret color for a collapsed selection, inherited. Unset: no caret is drawn. */
  caretColor?: Color;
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
  | { op: "scrollTo"; id: NodeId; x?: number; y?: number }
  /**
   * Selects UTF-16 offsets `start` (anchor) to `end` (focus) of the paragraph rooted at
   * `id`, clamped and snapped to grapheme boundaries; without both, clears it.
   */
  | { op: "setSelection"; id: NodeId; start: number; end: number }
  | { op: "setSelection"; id: NodeId; start?: never; end?: never };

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
  /**
   * The target's selection as UTF-16 offsets (anchor, focus), on `selectionChange`
   * events only; both missing when the selection was cleared.
   */
  selectionStart?: number;
  selectionEnd?: number;
}
