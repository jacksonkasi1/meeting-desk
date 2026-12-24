import { type RefObject, useEffect, useMemo, useRef } from "react";
import { changeDesk, useQuickNotes } from "@/stores/quick-notes";

export interface QuickList {
  toggle: () => void;
  /** Shows the list if need be, and goes to its search. */
  search: () => void;
}

/** The list of all notes beside the note. */
export function useQuickList(field: RefObject<HTMLInputElement | null>): QuickList {
  const open = useQuickNotes((s) => s.desk?.listOpen ?? false);
  const searching = useRef(false);
  useEffect(() => {
    if (open && searching.current) field.current?.focus();
    searching.current = false;
  }, [open, field]);
  return useMemo(
    () => ({
      toggle: () => void changeDesk({ listOpen: !useQuickNotes.getState().desk?.listOpen }),
      search: () => {
        if (useQuickNotes.getState().desk?.listOpen) return field.current?.select();
        searching.current = true;
        void changeDesk({ listOpen: true });
      },
    }),
    [field],
  );
}
