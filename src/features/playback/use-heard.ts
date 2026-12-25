import { useEffect, useState } from "react";
import { positionNow, usePlayer } from "./player";

/** Never sooner than this, so that a rounding cannot make it spin. */
const SOONEST_MS = 30;

export interface Heard<T> {
  value: T;
  /** The time in the meeting at which it may be another, or null if not by itself. */
  nextMs: number | null;
}

/**
 * Something that depends on the place in the sound, such as the word being
 * said. It is worked out again when the sound is moved and at the moment it is
 * due to change, and whoever uses it is drawn again only when it did change.
 */
export function useHeard<T>(read: (positionMs: number) => Heard<T>, nothing: T): T {
  const [value, setValue] = useState(nothing);
  useEffect(() => {
    let timer: ReturnType<typeof setTimeout> | undefined;
    const look = () => {
      clearTimeout(timer);
      const state = usePlayer.getState();
      if (!state.touched) return setValue(nothing);
      const now = positionNow(state);
      const heard = read(now);
      setValue(heard.value);
      if (state.playing && heard.nextMs !== null) {
        timer = setTimeout(look, Math.max(SOONEST_MS, (heard.nextMs - now) / state.speed));
      }
    };
    look();
    const stop = usePlayer.subscribe(look);
    return () => {
      stop();
      clearTimeout(timer);
    };
  }, [read, nothing]);
  return value;
}
