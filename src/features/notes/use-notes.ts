import { useCallback, useEffect, useState } from "react";
import { toAppError } from "@/services/api";
import { holdNotes, openNotes, saveNotes, useNotesStore } from "@/stores/notes";
import type { AppError } from "@/types";

/** The notes of a meeting, saved whenever they might be left. */
export function useNotes(meetingId: string) {
  const draft = useNotesStore((s) => s.drafts[meetingId]);
  const [error, setError] = useState<AppError | null>(null);
  const load = useCallback(() => {
    openNotes(meetingId).then(
      () => setError(null),
      (cause: unknown) => setError(toAppError(cause)),
    );
  }, [meetingId]);

  useEffect(() => {
    const release = holdNotes(meetingId);
    load();
    const save = () => void saveNotes(meetingId);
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
  }, [meetingId, load]);

  return { draft, error, reload: load };
}
