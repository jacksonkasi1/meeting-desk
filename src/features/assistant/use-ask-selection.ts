import { useEffect, useState } from "react";
import { isDialogOpen } from "@/lib/open-dialog";
import { useAssistantFocus } from "@/stores/assistant-focus";
import { readSelection, type Selected } from "./ask-selection";

/**
 * What is selected in a summary or a transcript, once the pointer is released.
 * It also becomes what "this" means to the Assistant.
 */
export function useAskSelection() {
  const [selected, setSelected] = useState<Selected | null>(null);

  useEffect(() => {
    const { select } = useAssistantFocus.getState();
    let pressed = false;
    let reported = false;
    const read = () => {
      if (pressed) return;
      const found = isDialogOpen() ? null : readSelection();
      setSelected(found);
      // The notes report their own selection, which is left alone.
      if (found || reported) select(found?.selection ?? null);
      reported = found !== null;
    };
    const onDown = (event: PointerEvent) => {
      pressed = true;
      const inside = event.target instanceof Element && event.target.closest("[data-ask-pop]");
      if (!inside) setSelected(null);
    };
    // The selection is only up to date after the release has been handled.
    const onUp = () => {
      pressed = false;
      setTimeout(read);
    };
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") setSelected(null);
    };
    document.addEventListener("selectionchange", read);
    document.addEventListener("pointerdown", onDown);
    document.addEventListener("pointerup", onUp);
    document.addEventListener("pointercancel", onUp);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("selectionchange", read);
      document.removeEventListener("pointerdown", onDown);
      document.removeEventListener("pointerup", onUp);
      document.removeEventListener("pointercancel", onUp);
      document.removeEventListener("keydown", onKey);
    };
  }, []);

  return { selected, hide: () => setSelected(null) };
}
