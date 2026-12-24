import type { FloatForm, FloatPlace } from "@/types";

/** It grows out of its edge, towards the middle of the screen. */
export const ORIGIN: Record<FloatPlace, string> = {
  bottom: "origin-bottom",
  left: "origin-bottom-left",
  right: "origin-bottom-right",
};

const EDGE: Record<FloatPlace, string> = {
  bottom: "justify-center items-end",
  left: "justify-start",
  right: "justify-end",
};

/**
 * Where the drawing stands in its window. What grows upwards keeps its lower
 * edge; the pill and the buttons at a side stay in the middle.
 */
export function standing(form: FloatForm, place: FloatPlace): string {
  if (form === "dragged") return "items-center justify-center";
  if (place === "bottom") return EDGE.bottom;
  return `${EDGE[place]} ${form === "live" || form === "card" ? "items-end" : "items-center"}`;
}
