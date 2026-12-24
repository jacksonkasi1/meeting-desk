import type { Editor } from "@tiptap/react";
import { askAbout, askAssistant } from "@/stores/assistant";
import { covers, inView, scopeFor, useAssistant } from "@/stores/assistant-state";
import { newConversation, send } from "@/stores/assistant-talk";
import { useAssistantFocus } from "@/stores/assistant-focus";
import { saveNotes } from "@/stores/notes";
import { type TextKey, textOf } from "@/stores/texts";
import { rememberPlaces } from "../editor/places";
import { selectedWords } from "../editor/selected";
import type { Transform } from "./transforms";
import { WHOLE } from "./transforms";

const { getState: get, setState: set } = useAssistant;

/** The Assistant reads what is saved, and "this" is what is selected here. */
async function prepare(editor: Editor, key: TextKey): Promise<string | null> {
  const { meetingId, part } = textOf(key);
  const { selection } = editor.state;
  if (!selection.empty) rememberPlaces(key, selection);
  const words = selectedWords(editor.state);
  await saveNotes(key);
  const { focus, title, look } = useAssistantFocus.getState();
  if (part !== "quick" && focus?.meetingId === meetingId && focus.part !== part) look(meetingId, title ?? "", part);
  return words;
}

/** Asks for a change in the one conversation there is, without leaving the text. */
export async function transformHere(editor: Editor, key: TextKey, ask: NonNullable<Transform["ask"]>): Promise<void> {
  const { meetingId, part } = textOf(key);
  if (meetingId === null) return;
  const words = await prepare(editor, key);
  if (!covers(scopeFor(get().scope, inView()), meetingId)) newConversation();
  const selection = words ? { text: words, segmentIds: [] } : null;
  set({ quote: selection && { meetingId, part, selection, loose: false }, history: false });
  const text = ask(words ? "this" : WHOLE[part]);
  await send(text);
  // It was not typed, so it is not left to be finished.
  if (get().draft === text) set({ draft: "" });
}

/** A question of a person's own. The answer needs room, so the Assistant opens. */
export async function askHere(editor: Editor, key: TextKey, question: string): Promise<void> {
  const { meetingId } = textOf(key);
  if (meetingId === null) return;
  const words = await prepare(editor, key);
  if (words) askAbout({ text: words, segmentIds: [] }, meetingId, { text: question, send: true });
  else askAssistant(question);
}
