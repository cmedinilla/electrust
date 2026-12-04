/**
 * Stand-in for `@electrust/react-renderer/jsx-runtime` that renders Electrust's host
 * elements with React DOM: `<box>` becomes a flex `div` (column by default, like Taffy
 * in Electrust) and `<text>` a `div` or `span`. Only what the demo uses is mapped.
 */
import { Fragment, jsx as domJsx, jsxs as domJsxs } from "react/jsx-runtime";

type Props = Record<string, unknown> & { style?: Record<string, unknown> };
type Edges = number | { top?: number; right?: number; bottom?: number; left?: number };

function edges(value: Edges | undefined): string | undefined {
  if (value === undefined || typeof value === "number") return value === undefined ? undefined : `${value}px`;
  const { top = 0, right = 0, bottom = 0, left = 0 } = value;
  return `${top}px ${right}px ${bottom}px ${left}px`;
}

function toCss(style: Record<string, unknown> = {}): Record<string, unknown> {
  const { padding, margin, borderWidth, borderColor, ...rest } = style;
  const css: Record<string, unknown> = { ...rest };
  if (padding !== undefined) css.padding = edges(padding as Edges);
  if (margin !== undefined) css.margin = edges(margin as Edges);
  if (borderWidth !== undefined) {
    css.borderStyle = "solid";
    css.borderWidth = borderWidth;
    css.borderColor = borderColor;
  }
  return css;
}

function convert(type: unknown, props: Props): [unknown, Props] {
  if (type !== "box" && type !== "text") return [type, props];
  const { style, testID, ...rest } = props;
  const base =
    type === "box"
      ? { display: "flex", flexDirection: "column", boxSizing: "border-box", minWidth: 0, minHeight: 0 }
      : {};
  return ["div", { ...rest, "data-testid": testID, style: { ...base, ...toCss(style) } }];
}

export { Fragment };

export function jsx(type: unknown, props: Props, key?: string) {
  const [t, p] = convert(type, props);
  return domJsx(t as never, p, key);
}

export function jsxs(type: unknown, props: Props, key?: string) {
  const [t, p] = convert(type, props);
  return domJsxs(t as never, p, key);
}

export const jsxDEV = jsx;
