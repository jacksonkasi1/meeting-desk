import { create } from "zustand";
import { type NoteNode, notesText, toBlocks, toDoc } from "@/lib/note-blocks";
import { toAppError } from "@/services/api";
import { copyText } from "@/services/clipboard";
import { claimText, holdsText, releaseText, watchClaims } from "@/stores/claims";
import { sourceOf } from "@/stores/text-sources";
import { isShared } from "@/stores/texts";
import { notify } from "@/stores/toasts";
import type { AppError } from "@/types";

/**
 * Texts that are open or not saved yet, by their key: My thoughts, summaries
 * and quick notes (`stores/texts.ts`). This is the only place that saves them,
 * so what is here is always newer than what is saved, as long as no other
 * window writes them.
 */
export interface NotesDraft {
  blocks: NoteNode[];
  /** Counts the changes, and which of them are saved. */
  edits: number;
  saved: number;
  saving: boolean;
  /** Counts how often it was replaced by one from elsewhere. */
  loads: number;
  /** Why the last save failed. It is tried again. */
  problem: AppError | null;
  /** False once another window writes it. A click takes it back. */
  writable: boolean;
}

export const useNotesStore = create<{ drafts: Record<string, NotesDraft> }>(() => ({ drafts: {} }));

/** Short, because the app can be quit at any moment. */
const SAVE_AFTER_MS = 400;
const RETRY_MS = [2000, 5000, 15_000, 30_000];

/** What belongs to a text and is not shown. */
interface Work {
  /** Who needs the notes in memory: an editor, or a change being made. */
  holders: number;
  failures: number;
  /** What is saved, as far as this window knows. */
  known?: string;
  timer?: ReturnType<typeof setTimeout>;
  /** Saves, one at a time, so that none overtakes another. */
  last: Promise<void>;
}
const works = new Map<string, Work>();

function workOf(key: string): Work {
  const work = works.get(key) ?? { holders: 0, failures: 0, last: Promise.resolve() };
  works.set(key, work);
  return work;
}

export const draftOf = (key: string): NotesDraft | undefined =>
  useNotesStore.getState().drafts[key];

const put = (key: string, draft: NotesDraft) =>
  useNotesStore.setState(({ drafts }) => ({ drafts: { ...drafts, [key]: draft } }));

function change(key: string, next: Partial<NotesDraft>): void {
  const draft = draftOf(key);
  if (draft) put(key, { ...draft, ...next });
}

const mayWrite = (key: string) => !isShared(key) || holdsText(key);

/** Rust and this window put the attributes of a node in another order. */
const printOf = (doc: unknown): string =>
  JSON.stringify(doc ?? null, (_, value: unknown) =>
    value && typeof value === "object" && !Array.isArray(value)
      ? Object.fromEntries(Object.entries(value).sort(([a], [b]) => (a < b ? -1 : 1)))
      : value,
  );

/** Forgets notes that are closed and saved, so they do not stay in memory. */
function tidy(key: string): void {
  const draft = draftOf(key);
  if (workOf(key).holders > 0 || (draft && draft.edits !== draft.saved)) return;
  works.delete(key);
  void releaseText(key);
  useNotesStore.setState(({ drafts }) => ({
    drafts: Object.fromEntries(Object.entries(drafts).filter(([id]) => id !== key)),
  }));
}

function saveLater(key: string, delay: number): void {
  const work = workOf(key);
  clearTimeout(work.timer);
  work.timer = setTimeout(() => void saveNotes(key), delay);
}

async function save(key: string): Promise<void> {
  const draft = draftOf(key);
  if (!draft || draft.edits === draft.saved || !mayWrite(key)) return;
  const work = workOf(key);
  const doc = toDoc(draft.blocks);
  change(key, { saving: true });
  try {
    await sourceOf(key).save(doc);
    work.failures = 0;
    work.known = printOf(doc);
    // More may have been written meanwhile. That is still to be saved.
    change(key, { saving: false, saved: draft.edits, problem: null });
  } catch (cause) {
    const problem = toAppError(cause);
    // The meeting was deleted, and its notes with it.
    const gone = problem.code === "not_found";
    change(key, { saving: false, problem, ...(gone && { saved: draft.edits }) });
    if (gone) return;
    saveLater(key, RETRY_MS[Math.min(work.failures++, RETRY_MS.length - 1)] ?? SAVE_AFTER_MS);
  }
}

/** Saves now what is not saved yet. */
export function saveNotes(key: string): Promise<void> {
  const work = workOf(key);
  clearTimeout(work.timer);
  work.last = work.last.then(() => save(key)).finally(() => tidy(key));
  return work.last;
}

/** Whether nothing would be lost by closing it. */
export function isSaved(key: string): boolean {
  const draft = draftOf(key);
  return !draft || draft.edits === draft.saved;
}

/** Once a save that is under way has ended. */
export const whenSaved = (key: string): Promise<void> => workOf(key).last;

/** Shows another text instead, which is saved already. */
export function replaceDraft(key: string, blocks: NoteNode[]): void {
  const draft = draftOf(key);
  if (draft) change(key, { blocks, saved: draft.edits, loads: draft.loads + 1, problem: null });
}

export function editNotes(key: string, blocks: NoteNode[]): void {
  change(key, { blocks, edits: (draftOf(key)?.edits ?? 0) + 1 });
  saveLater(key, SAVE_AFTER_MS);
}

const opening = new Map<string, Promise<void>>();
/** Being saved for another window. Only after that can they come back. */
const leaving = new Map<string, Promise<void>>();

/** Shows what another window has written meanwhile, unless it is the same. */
function takeOver(key: string, draft: NotesDraft, doc: unknown): void {
  const unsaved = draft.edits !== draft.saved;
  if (unsaved && printOf(doc) === workOf(key).known) {
    change(key, { writable: mayWrite(key) });
    return saveLater(key, 0);
  }
  const { blocks } = draft;
  replaceDraft(key, toBlocks(doc));
  change(key, { writable: mayWrite(key) });
  if (!unsaved) return;
  notify("This was changed in another window. Your last words were not added.", {
    label: "Copy Them",
    run: () => void copyText(notesText(blocks)),
  });
}

async function open(key: string): Promise<void> {
  await leaving.get(key);
  if (isShared(key)) await claimText(key);
  try {
    const doc = await sourceOf(key).load();
    const draft = draftOf(key);
    if (draft?.writable) return;
    if (draft) takeOver(key, draft, doc);
    else if (workOf(key).holders > 0) {
      const blocks = toBlocks(doc);
      put(key, { blocks, edits: 0, saved: 0, saving: false, loads: 0, problem: null, writable: mayWrite(key) });
    }
    if (draftOf(key)) workOf(key).known = printOf(doc);
  } finally {
    if (!draftOf(key)?.writable) void releaseText(key);
  }
}

/** Loads a text to write in it. One that is not saved yet is shown as it was left. */
export function openNotes(key: string): Promise<void> {
  if (draftOf(key)?.writable) return Promise.resolve();
  const under = opening.get(key) ?? open(key).finally(() => opening.delete(key));
  opening.set(key, under);
  return under;
}

/** Saves a text and lets another window write it. Here it can still be read. */
function handOver(key: string): Promise<void> {
  change(key, { writable: false });
  const under = saveNotes(key)
    .then(() => releaseText(key))
    .finally(() => leaving.delete(key));
  leaving.set(key, under);
  return under;
}

/** While the window is hidden, nothing in it is written. */
let away = false;

/** Before the window is hidden. */
export async function leaveNotes(): Promise<void> {
  away = true;
  await Promise.all(Object.keys(useNotesStore.getState().drafts).map(handOver));
}

/** Once the window is shown again: what is open can be written at once. */
export async function returnToNotes(): Promise<void> {
  away = false;
  const open = Object.keys(useNotesStore.getState().drafts).filter((key) => workOf(key).holders > 0);
  await Promise.all(open.map((key) => openNotes(key).catch(() => undefined)));
}

/** Shares texts with the other windows. Once in each. */
export function followClaims(): () => void {
  return watchClaims(
    (key) => void handOver(key),
    (key) => {
      const draft = draftOf(key);
      if (away || !draft || draft.writable || workOf(key).holders === 0) return;
      void openNotes(key).catch(() => undefined);
    },
  );
}

/** Keeps the notes in memory. Returns a function for when they are not needed any more. */
export function holdNotes(key: string): () => void {
  workOf(key).holders += 1;
  return () => {
    workOf(key).holders -= 1;
    void saveNotes(key);
  };
}
