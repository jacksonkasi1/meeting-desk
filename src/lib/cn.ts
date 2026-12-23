import { clsx, type ClassValue } from "clsx";
import { extendTailwindMerge } from "tailwind-merge";

/** The text sizes in tokens.css. Unnamed, they would be taken for colours and
    dropped whenever a colour follows. */
const TEXT_SIZES = ["caption", "label", "body", "reading", "heading", "title", "timer"];

const merge = extendTailwindMerge({ extend: { theme: { text: TEXT_SIZES } } });

export function cn(...classes: ClassValue[]): string {
  return merge(clsx(classes));
}
