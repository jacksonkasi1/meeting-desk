import { type KeyboardEvent, type PointerEvent, useRef, useState } from "react";

const STEP = 16;

interface ResizableOptions {
  /** The width is remembered on this Mac under this name. */
  key: string;
  initial: number;
  min: number;
  max: number;
  /** The edge of the panel that is dragged: "left" for a panel on the right, "top" for the height of one at the bottom. */
  side: "left" | "right" | "top";
}

/** What `ResizeHandle` needs. Pass it on as it is. */
export type ResizeControls = ReturnType<typeof useResizable>["handle"];

const clamp = (value: number, min: number, max: number) => Math.min(max, Math.max(min, value));

/**
 * The width of a panel a person can drag, or change with the arrow keys.
 * Double-clicking the handle brings the first width back. With the side "top"
 * all of this holds for its height, and `width` is that height.
 */
export function useResizable({ key, initial, min, max, side }: ResizableOptions) {
  const [chosen, setChosen] = useState(() => Number(localStorage.getItem(key)) || initial);
  const [resizing, setResizing] = useState(false);
  const start = useRef<{ at: number; width: number } | null>(null);
  const width = clamp(chosen, min, max);
  const upright = side === "top";
  const outwards = side === "right" ? 1 : -1;
  const place = (event: PointerEvent) => (upright ? event.clientY : event.clientX);

  const keep = (next: number) => {
    const kept = clamp(next, min, max);
    setChosen(kept);
    localStorage.setItem(key, String(kept));
  };
  const end = () => {
    if (!start.current) return;
    start.current = null;
    setResizing(false);
    keep(width);
  };

  const handle = {
    side,
    resizing,
    "aria-valuenow": Math.round(width),
    "aria-valuemin": min,
    "aria-valuemax": max,
    onPointerDown: (event: PointerEvent<HTMLElement>) => {
      if (event.button !== 0) return;
      event.currentTarget.setPointerCapture?.(event.pointerId);
      start.current = { at: place(event), width };
      setResizing(true);
    },
    onPointerMove: (event: PointerEvent) => {
      const from = start.current;
      if (from) setChosen(clamp(from.width + (place(event) - from.at) * outwards, min, max));
    },
    onPointerUp: end,
    onPointerCancel: end,
    onDoubleClick: () => keep(initial),
    onKeyDown: (event: KeyboardEvent) => {
      const [less, more] = upright ? ["ArrowUp", "ArrowDown"] : ["ArrowLeft", "ArrowRight"];
      const widths: Record<string, number> = {
        [less]: width - STEP * outwards,
        [more]: width + STEP * outwards,
        Home: min,
        End: max,
      };
      const next = widths[event.key];
      if (next === undefined) return;
      event.preventDefault();
      keep(next);
    },
  };
  return { width, resizing, handle };
}
