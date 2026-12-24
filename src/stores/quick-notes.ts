import { create } from "zustand";
import { coalesce } from "@/lib/coalesce";
import { isEmpty } from "@/lib/note-blocks";
import { on, toAppError } from "@/services/api";
import { quickNotes } from "@/services/quick-notes";
import { windows } from "@/services/windows";
import { draftOf, isSaved, saveNotes } from "@/stores/notes";
import { quickKey } from "@/stores/texts";
import { attempt, notify, notifyHint } from "@/stores/toasts";
import type { AppError, QuickDesk, QuickNoteInfo } from "@/types";

interface QuickNotesState {
  /** Which notes are open, and how a person left the window. */
  desk: QuickDesk | null;
  /** All of them, last changed first. */
  notes: QuickNoteInfo[] | null;
  /** Why they could not be loaded. */
  error: AppError | null;
  /** The large window. Not kept: the window opens small. */
  large: boolean;
  /** Counts the times the note should take the keyboard. */
  asked: number;
}

export const useQuickNotes = create<QuickNotesState>(() => ({
  desk: null,
  notes: null,
  error: null,
  large: false,
  asked: 1,
}));

const { getState: get, setState: set } = useQuickNotes;

/** As Rust allows. */
const MAX_OPEN = 12;

export const titleOf = ({ title }: Pick<QuickNoteInfo, "title">): string => title || "Untitled";

export const loadNotes = coalesce(async () => {
  try {
    set({ notes: await quickNotes.list(null), error: null });
  } catch (cause) {
    set({ error: toAppError(cause) });
  }
});

/** One after the other, so that the last one stays. */
let saving = Promise.resolve<unknown>(undefined);

export function changeDesk(change: Partial<QuickDesk>): Promise<unknown> {
  const { desk } = get();
  if (!desk) return saving;
  const next = { ...desk, ...change };
  set({ desk: next });
  saving = saving.then(() => attempt(() => quickNotes.saveDesk(next)));
  return saving;
}

const focus = () => set(({ asked }) => ({ asked: asked + 1 }));

export function openNote(id: string, at?: number): void {
  const { desk } = get();
  if (!desk) return;
  let { open } = desk;
  if (!open.includes(id)) {
    // The one that was opened first makes room. It stays in the list.
    const leaves = open.length < MAX_OPEN ? null : open.find((other) => other !== desk.current);
    open = open.filter((other) => other !== leaves);
    open = open.toSpliced(at ?? open.length, 0, id);
  }
  void changeDesk({ open, current: id });
  focus();
}

/** An empty note that is open already will do. */
export async function newNote(): Promise<void> {
  const open = get().desk?.open ?? [];
  const blank = open.find((id) => {
    const draft = draftOf(quickKey(id));
    return draft && isEmpty(draft.blocks);
  });
  const id = blank ?? (await attempt(quickNotes.add));
  if (id) openNote(id);
}

/** The tabs without this one, and the one beside it if it was shown. */
function without(id: string): Pick<QuickDesk, "open" | "current"> {
  const { open = [], current = null } = get().desk ?? {};
  const at = open.indexOf(id);
  const rest = open.filter((other) => other !== id);
  return { open: rest, current: current === id ? (rest[at] ?? rest.at(-1) ?? null) : current };
}

/** Closes a tab, and the window with the last one. An empty note goes with its tab. */
export async function closeNote(id: string): Promise<void> {
  await saveNotes(quickKey(id));
  if (!isSaved(quickKey(id))) {
    notifyHint("This note is not saved yet, so it stays open. Meeting Desk keeps trying.");
    return;
  }
  const rest = without(id);
  void changeDesk(rest);
  if (rest.open.length === 0) await attempt(windows.close);
  else focus();
}

async function bringBack(id: string, at: number): Promise<void> {
  const back = await attempt(async () => {
    await quickNotes.bringBack(id);
    return true;
  });
  if (back) openNote(id, at < 0 ? undefined : at);
}

/** At once, with a way back for as long as the message stays. */
export async function deleteNote(id: string): Promise<void> {
  const at = get().desk?.open.indexOf(id) ?? -1;
  const deleted = await attempt(async () => {
    await saveNotes(quickKey(id));
    await quickNotes.remove(id);
    return true;
  });
  if (!deleted) return;
  if (at >= 0) void changeDesk(without(id));
  notify("Note deleted", { label: "Undo", run: () => void bringBack(id, at) });
  if (get().desk?.open.length === 0) await newNote();
  else focus();
}

export async function resizeWindow(large: boolean): Promise<void> {
  await attempt(async () => {
    await windows.resizeQuickNotes(large);
    set({ large });
  });
}

async function show(): Promise<void> {
  try {
    if (!get().desk) set({ desk: await quickNotes.desk() });
    const { desk } = get();
    const wanted = await quickNotes.wanted();
    if (wanted) openNote(wanted);
    else if (!desk?.open.length) await newNote();
    else if (!desk.current) openNote(desk.open.at(-1) ?? "");
    else focus();
  } catch (cause) {
    set({ error: toAppError(cause) });
  }
}

/** One after the other: two at once would each make a new note. */
let showing = Promise.resolve();

/** Whenever the window is shown: the note that was asked for, or how it was left. */
export function showNotes(): Promise<void> {
  showing = showing.then(show);
  return showing;
}

/** Keeps the list current. Returns a cleanup function. */
export function followQuickNotes(): () => void {
  void loadNotes();
  const subscriptions = [
    on("quick-notes-changed", () => void loadNotes()),
    // One that is deleted lets go of its notes.
    on("meetings-changed", () => void loadNotes()),
  ];
  return () => subscriptions.forEach((unsubscribe) => unsubscribe());
}
