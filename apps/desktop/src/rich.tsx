import { Fragment, type ReactNode } from "react";
import { t } from "./i18n";

/**
 * Like `t()`, for a sentence with something other than text in it: Each
 * `{name}` is replaced by the node of that name, wherever the language puts
 * it in the sentence.
 */
export function rich(text: string, parts: Record<string, ReactNode>): ReactNode[] {
  return t(text)
    .split(/(\{\w+\})/)
    .filter((piece) => piece !== "")
    .map((piece, index) => {
      const name = /^\{(\w+)\}$/.exec(piece)?.[1];
      return <Fragment key={index}>{name !== undefined && name in parts ? parts[name] : piece}</Fragment>;
    });
}
