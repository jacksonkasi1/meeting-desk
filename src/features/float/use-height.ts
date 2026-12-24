import { type RefObject, useCallback, useEffect, useRef } from "react";
import { float } from "@/services/float";
import { tell } from "./tell";

/** As long as the bar takes to change its shape; see dictation-bar.css. */
const MORPH_MS = 460;

const spaceIn = (stage: Element | null): number => {
  if (!stage) return 0;
  const { paddingTop, paddingBottom } = getComputedStyle(stage);
  return (parseFloat(paddingTop) || 0) + (parseFloat(paddingBottom) || 0);
};

/**
 * Tells Rust how tall the window has to be for a drawing of this height on the
 * stage: before it grows, and after it has shrunk.
 */
export function useHeight(stageRef: RefObject<HTMLElement | null>): (height: number) => void {
  const last = useRef(0);
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  useEffect(() => () => clearTimeout(timer.current), []);
  return useCallback(
    (height: number) => {
      const all = Math.ceil(height + spaceIn(stageRef.current));
      clearTimeout(timer.current);
      if (all === last.current) return;
      const send = () => {
        last.current = all;
        tell(float.height(all));
      };
      if (all > last.current) send();
      else timer.current = setTimeout(send, MORPH_MS);
    },
    [stageRef],
  );
}
