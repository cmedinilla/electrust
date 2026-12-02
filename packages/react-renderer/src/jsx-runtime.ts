/**
 * JSX runtime entry for `"jsxImportSource": "@electrust/react-renderer"`.
 *
 * At runtime this is exactly React's automatic runtime. At type level it swaps in an
 * Electrust-specific `JSX` namespace whose intrinsic elements are only the ones the
 * native engine understands (`<box>`, `<text>`), so `<div>` is a compile error.
 */
import type * as React from "react";
import type { BoxProps, TextProps } from "./jsx.ts";

export { Fragment, jsx, jsxs } from "react/jsx-runtime";

export namespace JSX {
  export type ElementType = React.JSX.ElementType;
  export interface Element extends React.JSX.Element {}
  export interface ElementClass extends React.JSX.ElementClass {}
  export interface ElementAttributesProperty extends React.JSX.ElementAttributesProperty {}
  export interface ElementChildrenAttribute extends React.JSX.ElementChildrenAttribute {}
  export type LibraryManagedAttributes<C, P> = React.JSX.LibraryManagedAttributes<C, P>;
  export interface IntrinsicAttributes extends React.JSX.IntrinsicAttributes {}
  export interface IntrinsicClassAttributes<T> extends React.JSX.IntrinsicClassAttributes<T> {}
  export interface IntrinsicElements {
    box: BoxProps;
    text: TextProps;
  }
}
