import { useCallback, useEffect, useState } from "react";
import { toAppError } from "@/services/api";
import { holdNotes, openNotes, saveNotes, useNotesStore } from "@/stores/notes";
import type { TextKey } from "@/stores/texts";
import type { AppError } from "@/types";

/** A text and its editor's needs: loaded, and saved whenever they might be left. */
export function useNotes(key: TextKey) {
  const ready = useNotesStore((s) => key in s.drafts);
  const [error, setError] = useState<AppError | null>(null);
  const load = useCallback(() => {
    openNotes(key).then(
      () => setError(null),
      (cause: unknown) => setError(toAppError(cause)),
    );
  }, [key]);

  useEffect(() => {
    const release = holdNotes(key);
    load();
    const save = () => void saveNotes(key);
    // The Command key comes before ⌘Q and ⌘W, which leave no time to save.
    const onKeyDown = (event: KeyboardEvent) => event.key === "Meta" && save();
    window.addEventListener("keydown", onKeyDown);
    window.addEventListener("blur", save);
    window.addEventListener("pagehide", save);
    return () => {
      window.removeEventListener("keydown", onKeyDown);
      window.removeEventListener("blur", save);
      window.removeEventListener("pagehide", save);
      release();
    };
  }, [key, load]);

  return { ready, error, reload: load };
}
