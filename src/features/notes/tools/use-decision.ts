import type { Editor } from "@tiptap/react";
import type { TextKey } from "@/stores/texts";
import type { DecisionProps } from "./decision";
import { useChecklist } from "./use-checklist";
import { useSuggestion } from "./use-suggestion";

/** The change that is shown in this text, whoever made it, and what can be done with it. */
export function useDecision(editor: Editor, key: TextKey): { decision: DecisionProps | null; startChecklist: () => void } {
  const checklist = useChecklist(editor);
  const suggestion = useSuggestion(editor, key);
  return { decision: ofChecklist(checklist) ?? ofSuggestion(suggestion), startChecklist: checklist.start };
}

function ofChecklist({ step, apply, undo, close }: ReturnType<typeof useChecklist>): DecisionProps | null {
  if (!step) return null;
  return { applied: step === "applied", onApply: apply, onReject: close, onUndo: undo, onClose: close };
}

function ofSuggestion(suggestion: ReturnType<typeof useSuggestion>): DecisionProps | null {
  const { count, applied, busy, error, apply, reject, undo, close } = suggestion;
  if (count === 0 && !applied) return null;
  return {
    applied: count === 0,
    count,
    busy,
    error,
    onApply: () => void apply(),
    onReject: () => void reject(),
    onUndo: () => void undo(),
    onClose: close,
  };
}
