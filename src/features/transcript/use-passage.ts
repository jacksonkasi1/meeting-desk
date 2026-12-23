import { type RefObject, useState } from "react";
import type { Segment } from "@/types";
import type { SegmentListHandle } from "./use-virtual-rows";

/** Which passage has the keyboard and which one is being edited. */
export function usePassage(visible: Segment[], list: RefObject<SegmentListHandle | null>) {
  const [activeId, setActiveId] = useState<string | null>(null);
  const [editingId, setEditingId] = useState<string | null>(null);

  const finishEditing = (id: string) => {
    setEditingId(null);
    // Return to the row only if the editor still had the keyboard.
    if (document.activeElement?.tagName === "TEXTAREA") {
      list.current?.focus(visible.findIndex((s) => s.id === id));
    }
  };

  /** Goes to the next or previous passage to check, and round at the ends. */
  const stepFlagged = (by: 1 | -1) => {
    const flagged = visible.flatMap((s, index) => (s.review.length > 0 ? [index] : []));
    const from = activeId ? visible.findIndex((s) => s.id === activeId) : -1;
    const next =
      by === 1
        ? (flagged.find((index) => index > from) ?? flagged[0])
        : (flagged.findLast((index) => index < from) ?? flagged.at(-1));
    if (next !== undefined) list.current?.focus(next);
  };

  return { activeId, setActiveId, editingId, setEditingId, finishEditing, stepFlagged };
}
