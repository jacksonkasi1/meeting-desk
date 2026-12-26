import { create } from "zustand";
import { notifyDone } from "@/stores/brief";
import { copyText } from "@/services/clipboard";
import { dictation, onFloat } from "@/services/float";
import { attempt, notify, notifyError, notifyFixable } from "@/stores/toasts";
import type { DictationStatus } from "@/types";
import { HELP_LABEL } from "./help";
import { insertInField, isTextField, type TextField } from "./insert-in-field";
import { WHY } from "./not-typed";
import { isDictating } from "./phase";

/**
 * Dictation into the texts of this window. It has nothing to do with the
 * microphone of a meeting, and the floating control stays at rest meanwhile.
 */
interface HereState {
  /** The text it was started for. Null when none is. */
  field: string | null;
  status: DictationStatus;
}

export interface DictationField {
  insert: (text: string) => void;
  hasKeyboard: () => boolean;
}

const IDLE: DictationStatus = { phase: "idle" };
/** Asked for, and not answered yet. */
const ASKED: DictationStatus = { phase: "starting", id: 0 };
/** The tick. */
const DONE_MS = 900;

export const useDictationHere = create<HereState>(() => ({ field: null, status: IDLE }));

/** Stands for a field without a microphone of its own, such as a search. */
export const PLAIN = "plain";
let plain: TextField | null = null;

const fields = new Map<string, DictationField>();
/** Cancellations on their way: words that arrive meanwhile are not wanted. */
let cancelling = 0;

/** The last one that is over here. Nothing about it is shown again. */
let ended = 0;

function forget(): void {
  const { status } = useDictationHere.getState();
  if ("id" in status && status.id > 0) ended = status.id;
  useDictationHere.setState({ field: null, status: IDLE });
}

/** The text with the cursor, when it was the shortcut that started it. */
function fieldWithKeyboard(): string | null {
  for (const [id, field] of fields) if (field.hasKeyboard()) return id;
  plain = isTextField(document.activeElement) ? document.activeElement : null;
  return plain && PLAIN;
}

/** Starts for a text, or finishes if it is dictated into already. */
export async function dictateInto(id: string): Promise<void> {
  const { field, status } = useDictationHere.getState();
  if (isDictating(status)) {
    if (field === id) {
      if (status.phase !== "finishing") await attempt(dictation.here);
      return;
    }
    await cancelDictation();
  }
  useDictationHere.setState({ field: id, status: ASKED });
  const asked = await attempt(async () => {
    await dictation.here();
    return true;
  });
  if (!asked && useDictationHere.getState().status === ASKED) forget();
}

/** Writes what was said so far and lets go of the microphone. */
export function finishDictation(): void {
  const { field, status } = useDictationHere.getState();
  if (field !== null && isDictating(status)) void dictateInto(field);
}

export async function cancelDictation(): Promise<void> {
  forget();
  cancelling += 1;
  await attempt(dictation.cancel);
  cancelling -= 1;
}

/** Esc: nothing is written here, but what was said comes back to be copied. */
export async function escapeDictation(): Promise<void> {
  const { status } = useDictationHere.getState();
  // Not answered yet, so there is nothing to keep.
  if (status === ASKED) return cancelDictation();
  await attempt(dictation.escape);
}

function onStatus(status: DictationStatus): void {
  if (cancelling > 0) return;
  const { field: known, status: before } = useDictationHere.getState();
  const starts = isDictating(status) && "id" in status && status.id !== ended;
  const field = known ?? (starts ? fieldWithKeyboard() : null);
  // What was copied is said even when the field is gone.
  if (field === null && status.phase !== "card" && status.phase !== "failed") return;
  switch (status.phase) {
    case "idle":
      // Still about the one before.
      if (before !== ASKED) forget();
      return;
    case "failed": {
      const { error, help } = status;
      forget();
      void dictation.dismiss().catch(() => undefined);
      if (help) notifyFixable(error, { label: HELP_LABEL[help], run: () => void attempt(() => dictation.help(help)) });
      else notifyError(error);
      return;
    }
    case "card": {
      const { text, copied, why } = status;
      forget();
      void dictation.dismiss().catch(() => undefined);
      if (copied) notifyDone("Copied");
      else notify(why ? WHY[why] : "Your words are ready.", { label: "Copy", run: () => void copyText(text) });
      return;
    }
    case "done":
      setTimeout(() => {
        if (useDictationHere.getState().status === status) forget();
      }, DONE_MS);
  }
  useDictationHere.setState({ field, status });
}

/** To the text it was started for, or else to where the cursor is. */
function onInsert(text: string): void {
  if (cancelling > 0) return;
  const { field } = useDictationHere.getState();
  if (field === PLAIN && plain?.isConnected) return insertInField(plain, text);
  const own = field === null ? undefined : fields.get(field);
  const target = own ?? [...fields.values()].find((other) => other.hasKeyboard());
  if (target) return target.insert(text);
  const active = document.activeElement;
  if (isTextField(active)) return insertInField(active, text);
  notify("There was no text to write in.", { label: "Copy", run: () => void copyText(text) });
}

let followers = 0;
let unfollow: (() => void)[] = [];

/** Listens for dictation while something in this window can take it. */
export function followDictation(): () => void {
  if (followers++ === 0) unfollow = [onFloat("dictation-status", onStatus), onFloat("dictation-insert", onInsert)];
  return () => {
    if (--followers > 0) return;
    unfollow.forEach((stop) => stop());
    unfollow = [];
  };
}

/** Offers a text for dictation. When it leaves the screen, dictating into it ends. */
export function offerField(id: string, field: DictationField): () => void {
  const stop = followDictation();
  fields.set(id, field);
  return () => {
    if (fields.get(id) !== field) return stop();
    fields.delete(id);
    const now = useDictationHere.getState();
    if (now.field === id) {
      if (isDictating(now.status)) void cancelDictation();
      else forget();
    }
    stop();
  };
}
