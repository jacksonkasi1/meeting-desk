import { useEffect } from "react";
import { isDialogOpen } from "@/lib/open-dialog";
import { type MeetingView, type ViewTab, VIEWS } from "./use-view";

/** ⌘1, ⌘2 and ⌘3 for the views of a meeting, in the order of the tabs. */
export function useViewKeys(show: (view: MeetingView) => void, order: ViewTab[] = VIEWS): void {
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (!event.metaKey || event.shiftKey || event.altKey || event.ctrlKey) return;
      const view = order[Number(event.key) - 1];
      if (!view || isDialogOpen()) return;
      event.preventDefault();
      show(view.id);
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [show, order]);
}
