export type WindowLabel = "main" | "float" | "notetaker" | "quick-notes" | "rewrite";

const LABELS: Record<string, WindowLabel> = {
  "float.html": "float",
  "notetaker.html": "notetaker",
  "quick-notes.html": "quick-notes",
  "rewrite.html": "rewrite",
};

/** Each small window has a page of its own, named as Rust names the window. */
export const windowLabel = (): WindowLabel => LABELS[window.location.pathname.split("/").at(-1) ?? ""] ?? "main";
