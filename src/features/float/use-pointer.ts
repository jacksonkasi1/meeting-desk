import { useEffect, useRef, useState } from "react";
import { onFloat } from "@/services/float";
import type { FloatForm, FloatPoint } from "@/types";

const nameAt = (point: FloatPoint | null): string | null =>
  (point && document.elementFromPoint(point.x, point.y)?.closest<HTMLElement>("[data-point]")?.dataset.point) ?? null;

/**
 * The name of what is pointed at. WebKit does not report hovering in a window
 * that is not the key window, so the place of the pointer comes from Rust.
 */
export function usePointer(form: FloatForm | undefined): string | null {
  const [pointed, setPointed] = useState<string | null>(null);
  const last = useRef<FloatPoint | null>(null);
  useEffect(
    () =>
      onFloat("float-pointer", (point) => {
        last.current = point;
        setPointed(nameAt(point));
      }),
    [],
  );
  // Something else can appear under a pointer that rests.
  useEffect(() => {
    const frame = requestAnimationFrame(() => setPointed(nameAt(last.current)));
    return () => cancelAnimationFrame(frame);
  }, [form]);
  return pointed;
}
