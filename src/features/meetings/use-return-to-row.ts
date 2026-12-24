import { useEffect, useRef } from "react";
import { isPageFocus } from "@/hooks/use-page-focus";
import { useNav } from "@/stores/nav";

/** Coming back from a meeting shows its row again, with the keyboard on it. */
export function useReturnToRow(listed: boolean): void {
  const { route, before } = useNav.getState();
  const from = useRef(route.name === "meetings" && before.name === "transcript" ? before.id : null);
  useEffect(() => {
    if (!listed || !from.current) return;
    const row = document.querySelector<HTMLElement>(`[data-meeting="${CSS.escape(from.current)}"]`);
    from.current = null;
    row?.scrollIntoView({ block: "center" });
    if (isPageFocus()) row?.querySelector<HTMLElement>("[data-nav-item]")?.focus({ preventScroll: true });
  }, [listed]);
}
