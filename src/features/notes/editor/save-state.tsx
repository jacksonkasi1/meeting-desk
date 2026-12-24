import { useEffect, useState } from "react";
import { errorText } from "@/lib/error-text";
import { useNotesStore } from "@/stores/notes";
import type { TextKey } from "@/stores/texts";

const SLOW_MS = 1000;
const SAID_MS = 1500;

/** Nothing as long as saving goes without saying. */
export function SaveState({ textKey }: { textKey: TextKey }) {
  const problem = useNotesStore((s) => s.drafts[textKey]?.problem ?? null);
  const saving = useNotesStore((s) => s.drafts[textKey]?.saving ?? false);
  const [slow, setSlow] = useState(false);
  useEffect(() => {
    const timer = setTimeout(() => setSlow(saving), saving ? SLOW_MS : SAID_MS);
    return () => clearTimeout(timer);
  }, [saving]);
  if (!problem && !slow) return null;
  return (
    <p
      role="status"
      className={`mr-auto rounded-control bg-canvas px-2 py-1 text-caption animate-fade-in ${problem ? "text-warn-text" : "text-muted"}`}
    >
      {problem ? `Not saved yet, trying again. ${errorText(problem)}` : saving ? "Saving…" : "Saved"}
    </p>
  );
}
