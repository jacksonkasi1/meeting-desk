import { type RefObject, useLayoutEffect } from "react";
import { useShownVersion } from "@/stores/shown-version";

/** Tells whether a panel lies over the page instead of beside it. The styles decide that (`SidePanel`). */
export function useOverPage(panel: RefObject<HTMLElement | null>): boolean {
  useLayoutEffect(() => {
    const look = () => {
      if (panel.current) useShownVersion.setState({ over: getComputedStyle(panel.current).position === "absolute" });
    };
    look();
    window.addEventListener("resize", look);
    return () => window.removeEventListener("resize", look);
  }, [panel]);
  return useShownVersion((s) => s.over);
}
