import { type MouseEvent, type PointerEvent, useCallback, useEffect, useRef } from "react";
import { float } from "@/services/float";
import { tell } from "./tell";

/** Less is an unsteady hand. */
const SLOP = 4;

/** Pressing and moving takes the control along. Rust does that; here it only must not press too. */
export function useDrag(allowed: boolean) {
  const stop = useRef<(() => void) | null>(null);
  const dragged = useRef(false);
  useEffect(() => () => stop.current?.(), []);

  const onPointerDown = useCallback(
    ({ button, screenX, screenY }: PointerEvent) => {
      dragged.current = false;
      stop.current?.();
      if (!allowed || button !== 0) return;
      const listening = new AbortController();
      stop.current = () => listening.abort();
      const onMove = (event: globalThis.PointerEvent) => {
        if (Math.hypot(event.screenX - screenX, event.screenY - screenY) < SLOP) return;
        dragged.current = true;
        listening.abort();
        tell(float.drag());
      };
      const { signal } = listening;
      window.addEventListener("pointermove", onMove, { signal });
      window.addEventListener("pointerup", () => listening.abort(), { signal });
      window.addEventListener("pointercancel", () => listening.abort(), { signal });
    },
    [allowed],
  );
  const onClickCapture = useCallback((event: MouseEvent) => {
    if (!dragged.current) return;
    dragged.current = false;
    event.preventDefault();
    event.stopPropagation();
  }, []);
  return { onPointerDown, onClickCapture };
}
