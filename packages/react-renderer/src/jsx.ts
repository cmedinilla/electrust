/**
 * Props of Electrust's intrinsic elements (`<box>`, `<text>`).
 *
 * They are exposed to TypeScript through this package's own JSX namespace
 * (see `jsx-runtime.ts`), not by augmenting React's, because React's global JSX
 * already defines `<text>` as an SVG element.
 */
import type { ReactNode, Ref } from "react";
import type { Style, UiEvent } from "./protocol.ts";

export type ElectrustEventHandler = (event: UiEvent) => void;

export interface EventProps {
  onClick?: ElectrustEventHandler;
  onPointerDown?: ElectrustEventHandler;
  onPointerUp?: ElectrustEventHandler;
  onPointerEnter?: ElectrustEventHandler;
  onPointerLeave?: ElectrustEventHandler;
  /** A scroll container's offset changed; the event carries `scrollX` and `scrollY`. */
  onScroll?: ElectrustEventHandler;
}

export interface BoxProps extends EventProps {
  style?: Style;
  testID?: string;
  children?: ReactNode;
  ref?: Ref<unknown>;
  key?: string | number;
}

export interface TextProps extends EventProps {
  /**
   * The selection of this paragraph changed through input or a content change (not
   * through `setSelection`). The event carries `selectionStart` and `selectionEnd`, or
   * neither when the selection was cleared. Only read on the outermost `<text>`.
   */
  onSelectionChange?: ElectrustEventHandler;
  style?: Style;
  testID?: string;
  /** Text content: strings, numbers or nested inline elements. */
  children?: ReactNode;
  ref?: Ref<unknown>;
  key?: string | number;
}
