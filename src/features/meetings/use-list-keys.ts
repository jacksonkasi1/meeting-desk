import { useEffect, useEffectEvent } from "react";
import type { Selection } from "@/hooks/use-selection";

/** Where keys mean something else. */
const ELSEWHERE =
  'input, textarea, [contenteditable="true"], [role="dialog"], [role="alertdialog"], [role="menu"]';

const focusedId = () =>
  document.activeElement?.closest<HTMLElement>("[data-meeting]")?.dataset.meeting ?? null;

interface ListKeys {
  order: string[];
  selection: Selection;
  onRename: (id: string) => void;
  onDelete: (ids: string[]) => void;
}

/**
 * The keys of a list of meetings, as in Finder. The arrows and Return belong to
 * the rows. Listens to the window, because a click on a Mac moves no keyboard.
 */
export function useListKeys({ order, selection, onRename, onDelete }: ListKeys): void {
  const handle = useEffectEvent((event: KeyboardEvent) => {
    const target = event.target as HTMLElement;
    if (target !== document.body && !target.closest("main")) return;
    if (target.closest(ELSEWHERE) || document.querySelector('[role="dialog"], [role="alertdialog"]')) return;
    const focused = focusedId();
    const one = focused ?? (selection.ids.length === 1 ? selection.ids[0] : undefined);
    if (event.metaKey) {
      if (event.key.toLowerCase() !== "a" || event.shiftKey) return;
      selection.all();
    } else if (event.key === "Escape" && selection.ids.length > 0) selection.clear();
    else if (event.key === "F2" && one) onRename(one);
    else if ((event.key === "Backspace" || event.key === "Delete") && (selection.ids.length > 0 || focused)) {
      onDelete(selection.ids.length > 0 ? selection.ids : [focused as string]);
    } else if (event.shiftKey && focused && (event.key === "ArrowDown" || event.key === "ArrowUp")) {
      // The rows have already moved the keyboard to the next one.
      const before = order[order.indexOf(focused) + (event.key === "ArrowDown" ? -1 : 1)];
      selection.extend(focused, before);
    } else return;
    event.preventDefault();
  });
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => handle(event);
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);
}
