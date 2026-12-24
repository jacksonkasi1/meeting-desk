import { useMemo } from "react";
import { useCommandKeys } from "@/hooks/use-command-keys";
import { closeNote, newNote, useQuickNotes } from "@/stores/quick-notes";
import type { QuickList } from "./use-quick-list";

/** ⌘E makes selected words code, as in every text. */
const hasSelection = () => (getSelection()?.toString() ?? "") !== "";

export function useQuickShortcuts(list: QuickList): void {
  const actions = useMemo(
    () => ({
      n: () => void newNote(),
      e: () => (hasSelection() ? false : list.toggle()),
      f: list.search,
      w: () => {
        const current = useQuickNotes.getState().desk?.current;
        if (current) void closeNote(current);
      },
    }),
    [list],
  );
  useCommandKeys(actions);
}
