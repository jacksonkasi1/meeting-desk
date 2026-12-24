import { AllSelection, type EditorState, TextSelection } from "@tiptap/pm/state";

/** The words that are selected, or null when it is something else. */
export function selectedWords({ selection, doc }: EditorState): string | null {
  const ofWords = selection instanceof TextSelection || selection instanceof AllSelection;
  if (!ofWords || selection.empty) return null;
  const text = doc.textBetween(selection.from, selection.to, "\n", " ").trim();
  return text || null;
}
