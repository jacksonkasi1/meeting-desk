import { create } from "zustand";
import { type NoteNode, toBlocks, toDoc } from "@/lib/note-blocks";
import { toAppError } from "@/services/api";
import { sourceOf } from "@/stores/text-sources";
import type { AppError } from "@/types";

/**
 * Texts that are open or not saved yet, by their key: My thoughts and
 * summaries (`stores/texts.ts`). This is the only place that saves them, so
 * what is here is always newer than what is saved.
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

/** Forgets notes that are closed and saved, so they do not stay in memory. */
function tidy(key: string): void {
  const draft = draftOf(key);
  if (workOf(key).holders > 0 || (draft && draft.edits !== draft.saved)) return;
  works.delete(key);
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
  if (!draft || draft.edits === draft.saved) return;
  const work = workOf(key);
  change(key, { saving: true });
  try {
    await sourceOf(key).save(toDoc(draft.blocks));
    work.failures = 0;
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

/** Notes that are not saved yet are shown as they were left. */
export async function openNotes(key: string): Promise<void> {
  if (draftOf(key)) return;
  const doc = await sourceOf(key).load();
  if (draftOf(key) || workOf(key).holders === 0) return;
  put(key, { blocks: toBlocks(doc), edits: 0, saved: 0, saving: false, loads: 0, problem: null });
}

/** Keeps the notes in memory. Returns a function for when they are not needed any more. */
export function holdNotes(key: string): () => void {
  workOf(key).holders += 1;
  return () => {
    workOf(key).holders -= 1;
    void saveNotes(key);
  };
}
