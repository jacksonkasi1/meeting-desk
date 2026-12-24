import { create } from "zustand";
import { type Edited, type EditedBlock, type Picture, toEdited, toSaved, withoutPicture } from "@/lib/note-blocks";
import { readPicture } from "@/lib/picture-file";
import { api, toAppError } from "@/services/api";
import { notifyError } from "@/stores/toasts";
import type { AppError } from "@/types";

/**
 * Notes that are open or not saved yet. This is the only place that changes
 * them, so what is here is always newer than what is saved.
 */
export interface NotesDraft extends Edited {
  /** Counts the changes, and which of them are saved. */
  edits: number;
  saved: number;
  /** Why the last save failed. It is tried again. */
  problem: AppError | null;
}

export const useNotesStore = create<{ drafts: Record<string, NotesDraft> }>(() => ({ drafts: {} }));

/** Short, because the app can be quit at any moment. */
const SAVE_AFTER_MS = 400;
const RETRY_MS = [2000, 5000, 15_000, 30_000];

/** What belongs to a meeting's notes and is not shown. */
interface Work {
  editors: number;
  failures: number;
  timer?: ReturnType<typeof setTimeout>;
  /** Saves and new pictures, one at a time, so that none overtakes another. */
  last: Promise<void>;
}
const works = new Map<string, Work>();

function workOf(meetingId: string): Work {
  const work = works.get(meetingId) ?? { editors: 0, failures: 0, last: Promise.resolve() };
  works.set(meetingId, work);
  return work;
}

const without = <T>(all: Readonly<Record<string, T>>, key: string): Record<string, T> =>
  Object.fromEntries(Object.entries(all).filter(([name]) => name !== key));

const draftOf = (meetingId: string): NotesDraft | undefined =>
  useNotesStore.getState().drafts[meetingId];

const put = (meetingId: string, draft: NotesDraft) =>
  useNotesStore.setState(({ drafts }) => ({ drafts: { ...drafts, [meetingId]: draft } }));

function change(meetingId: string, next: Partial<NotesDraft>): void {
  const draft = draftOf(meetingId);
  if (draft) put(meetingId, { ...draft, ...next });
}

const isSaved = ({ edits, saved, pictures }: NotesDraft) =>
  edits === saved && !Object.values(pictures).includes(null);

/** Forgets notes that are closed and saved, so they do not stay in memory. */
function tidy(meetingId: string): void {
  const draft = draftOf(meetingId);
  if (workOf(meetingId).editors > 0 || (draft && !isSaved(draft))) return;
  works.delete(meetingId);
  useNotesStore.setState(({ drafts }) => ({ drafts: without(drafts, meetingId) }));
}

function saveLater(meetingId: string, delay: number): void {
  const work = workOf(meetingId);
  clearTimeout(work.timer);
  work.timer = setTimeout(() => void saveNotes(meetingId), delay);
}

async function save(meetingId: string): Promise<void> {
  const draft = draftOf(meetingId);
  if (!draft || draft.edits === draft.saved) return;
  const work = workOf(meetingId);
  try {
    await api.saveNotes(meetingId, toSaved(draft));
    work.failures = 0;
    // More may have been written meanwhile. That is still to be saved.
    change(meetingId, { saved: draft.edits, problem: null });
  } catch (cause) {
    const problem = toAppError(cause);
    // The meeting was deleted, and its notes with it.
    if (problem.code === "not_found") return change(meetingId, { saved: draft.edits, problem });
    change(meetingId, { problem });
    saveLater(meetingId, RETRY_MS[Math.min(work.failures++, RETRY_MS.length - 1)] ?? SAVE_AFTER_MS);
  }
}

function inTurn(meetingId: string, run: () => Promise<void>): Promise<void> {
  const work = workOf(meetingId);
  work.last = work.last.then(run).finally(() => tidy(meetingId));
  return work.last;
}

/** Saves now what is not saved yet. */
export function saveNotes(meetingId: string): Promise<void> {
  clearTimeout(workOf(meetingId).timer);
  return inTurn(meetingId, () => save(meetingId));
}

export function editNotes(meetingId: string, blocks: EditedBlock[]): void {
  change(meetingId, { blocks, edits: (draftOf(meetingId)?.edits ?? 0) + 1 });
  saveLater(meetingId, SAVE_AFTER_MS);
}

/** Fills the place that `key` keeps for a picture, or takes it away again. */
export function addPicture(meetingId: string, key: string, file: File): Promise<void> {
  const settle = (picture: Picture | undefined) => {
    const draft = draftOf(meetingId);
    if (!draft) return;
    const pictures = picture ? { ...draft.pictures, [key]: picture } : without(draft.pictures, key);
    const blocks = picture ? draft.blocks : (withoutPicture(draft.blocks, key)?.blocks ?? draft.blocks);
    change(meetingId, { pictures, blocks, edits: draft.edits + 1 });
  };
  change(meetingId, { pictures: { ...draftOf(meetingId)?.pictures, [key]: null } });
  return inTurn(meetingId, async () => {
    try {
      const added = await api.addNotePicture(meetingId, await readPicture(file));
      settle(added.kind === "picture" ? added : undefined);
    } catch (cause) {
      settle(undefined);
      notifyError(toAppError(cause));
    }
    await save(meetingId);
  });
}

/** Notes that are not saved yet are shown as they were left. */
export async function openNotes(meetingId: string): Promise<void> {
  if (draftOf(meetingId)) return;
  const { blocks } = await api.getNotes(meetingId);
  if (draftOf(meetingId) || workOf(meetingId).editors === 0) return;
  put(meetingId, { ...toEdited(blocks), edits: 0, saved: 0, problem: null });
}

/** While an editor shows the notes. Returns a function for when it closes. */
export function holdNotes(meetingId: string): () => void {
  workOf(meetingId).editors += 1;
  return () => {
    workOf(meetingId).editors -= 1;
    void saveNotes(meetingId);
  };
}
