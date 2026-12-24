import { useEffect, useState } from "react";
import { float, onFloat } from "@/services/float";
import type { FloatForm, FloatStatus } from "@/types";
import { tell } from "./tell";

/** As long as `animate-float-in`. Rust waits 250 ms for `settled`. */
const LEAVE_MS = 160;
const SIZE: Record<FloatForm, number> = { rest: 0, dragged: 1, busy: 2, open: 3, call: 4, learn: 4, live: 5, card: 6 };

export interface Shown {
  status: FloatStatus;
  /** On its way out, before something smaller takes its place. */
  leaving: boolean;
}

const still = () => window.matchMedia("(prefers-reduced-motion: reduce)").matches;

/**
 * What the control shows. Growing shows the new form at once, because the
 * window has grown already. Shrinking lets the old one leave first, and then
 * tells Rust that the window can follow.
 */
export function useFloat(): Shown | null {
  const [shown, setShown] = useState<Shown | null>(null);
  useEffect(() => {
    let now: FloatStatus | null = null;
    let next: FloatStatus | null = null;
    let timer: ReturnType<typeof setTimeout> | undefined;

    const show = (status: FloatStatus) => {
      const shrunk = now !== null && SIZE[status.form] < SIZE[now.form];
      now = status;
      next = null;
      setShown({ status, leaving: false });
      // Once it is drawn.
      if (shrunk) requestAnimationFrame(() => tell(float.settled(status.form)));
    };
    const receive = (status: FloatStatus) => {
      const shrinks = now !== null && SIZE[status.form] < SIZE[now.form];
      // Under the pointer nothing may lag behind.
      if (!now || !shrinks || status.form === "dragged" || still()) {
        clearTimeout(timer);
        return show(status);
      }
      const leaving = next !== null;
      next = status;
      if (leaving) return;
      setShown({ status: now, leaving: true });
      timer = setTimeout(() => next && show(next), LEAVE_MS);
    };

    const stop = onFloat("float-status", receive);
    let gone = false;
    // An event that came first is newer.
    tell(float.ready().then((status) => !gone && !now && receive(status)));
    return () => {
      gone = true;
      clearTimeout(timer);
      stop();
    };
  }, []);
  return shown;
}
