import { create } from "zustand";
import { isOpen } from "@/lib/labels";
import { api, on, toAppError } from "@/services/api";
import { useJobs } from "@/stores/jobs";
import { useSettings } from "@/stores/settings";
import type { AppError, DroppedKind, Job } from "@/types";

/**
 * A file from the drop until its meeting is ready:
 * waiting, adding, added (it is a meeting now), done. Or failed.
 */
export interface ImportFile {
  path: string;
  state: "waiting" | "adding" | "added" | "failed" | "done";
  /** Once added. */
  meeting?: { id: string; title: string };
  /** Its transcription has been listed, so when it is gone the meeting is too. */
  listed?: boolean;
  /** Once transcribed, if a summary follows. */
  summary?: "waiting" | "writing";
  error?: AppError;
}

export interface ImportOptions {
  /** Undefined follows the settings. */
  language: string | null | undefined;
  separate: boolean;
}

export interface Box {
  left: number;
  top: number;
  width: number;
  height: number;
}

export interface Drag {
  kinds: DroppedKind[];
  /** The notes under it, another place in a meeting, or anywhere else. */
  place: "notes" | "meeting" | "window";
  /** The visible part of the notes, when over them. */
  area?: Box;
  /** Between which lines it would be put. */
  line?: Box;
}

interface ImportsState {
  files: ImportFile[];
  options: ImportOptions;
  /** The files not added yet stay so until a person continues. */
  stopped: boolean;
  /** What is being dragged over the window, and where it would go. */
  drag: Drag | null;
}

const NONE = { files: [], stopped: false, options: { language: undefined, separate: false } };

export const useImports = create<ImportsState>(() => ({ ...NONE, drag: null }));

const files = () => useImports.getState().files;

/** The latest job of the meeting a file became. */
export const jobOf = (file: ImportFile, jobs: Job[] | null): Job | undefined =>
  jobs?.findLast((job) => job.meetingId === file.meeting?.id);

/** Once every file is a finished meeting there is nothing left to show. */
const keep = (next: ImportFile[]) =>
  useImports.setState(next.every((file) => file.state === "done") ? NONE : { files: next });

const patch = (path: string, change: Partial<ImportFile>) =>
  keep(files().map((file) => (file.path === path ? { ...file, ...change } : file)));

// One change to the library at a time, in the order they were asked for.
let turn: Promise<unknown> = Promise.resolve();
function inTurn(work: () => Promise<void>): Promise<void> {
  const next = turn.then(work);
  turn = next.catch(() => undefined);
  return next;
}

/** Adds what waits, one by one, whichever screen is showing. */
function start(): void {
  void inTurn(async () => {
    const { stopped, options } = useImports.getState();
    const file = stopped ? undefined : files().find((f) => f.state === "waiting");
    if (!file) return;
    const { path } = file;
    patch(path, { state: "adding" });
    const { language = useSettings.getState().settings?.defaultLanguage ?? null, separate } = options;
    try {
      const { id, title } = await api.importAudio(path, language, separate);
      patch(path, { state: "added", meeting: { id, title } });
      follow();
    } catch (cause) {
      patch(path, { state: "failed", error: toAppError(cause) });
    }
    start();
  });
}

const waitingAgain = (path: string): ImportFile => ({ path, state: "waiting" });

/** Adds files at once. One that is already on its way is not added twice. */
export function addFiles(paths: string[]): void {
  const wanted = new Set(paths);
  const over = (file: ImportFile) => file.state === "done" || file.state === "failed";
  const kept = files().filter((file) => !(over(file) && wanted.has(file.path)));
  const known = new Set(kept.map((file) => file.path));
  const added = [...wanted].filter((path) => !known.has(path));
  if (added.length === 0) return;
  useImports.setState({ files: [...kept, ...added.map(waitingAgain)], stopped: false });
  start();
}

/** Its transcription has not begun, so it can still be changed or removed. */
export const isHeld = (file: ImportFile, job: Job | undefined): boolean =>
  file.state === "waiting" || (file.state === "added" && (!job || job.state === "queued"));

/**
 * Files are meetings at once, so that none is lost if the app quits. One whose
 * transcription has not begun can be taken back, unless a person has used it.
 */
async function takeBack(wanted: (file: ImportFile) => boolean): Promise<void> {
  const added = files().filter((file) => file.state === "added" && wanted(file));
  if (added.length === 0) return;
  const [jobs, meetings] = await Promise.all([
    api.listJobs(),
    api.listMeetings({ text: null, statuses: ["queued"], fromMs: null, toMs: null, folderId: null }),
  ]);
  for (const { path, meeting } of added) {
    const now = meetings.find((item) => item.meeting.id === meeting?.id)?.meeting;
    const waits = jobs.some((job) => job.meetingId === now?.id && job.state === "queued");
    if (!now || !waits || now.title !== meeting?.title || now.folderId !== null) continue;
    if ((await api.getNotesDocument(now.id)).doc !== null) continue;
    if (!(await api.takeBackImport(now.id))) continue;
    keep(files().map((file) => (file.path === path ? waitingAgain(path) : file)));
  }
}

const held = (file: ImportFile) => isHeld(file, jobOf(file, useJobs.getState().jobs));

/** Files being transcribed are finished; the others wait for `continueFiles`. */
export function stopFiles(): Promise<void> {
  useImports.setState({ stopped: true });
  return inTurn(() => takeBack(held));
}

export function continueFiles(): void {
  useImports.setState({ stopped: false });
  start();
}

export function retryFiles(): void {
  keep(files().map((file) => (file.state === "failed" ? waitingAgain(file.path) : file)));
  continueFiles();
}

/** For every file that is not being transcribed yet. */
export async function setImportOptions(change: Partial<ImportOptions>): Promise<void> {
  useImports.setState((s) => ({ options: { ...s.options, ...change } }));
  try {
    await inTurn(() => takeBack(held));
  } finally {
    start();
  }
}

/** Leaves the original file where it is. */
export function removeFile(path: string): Promise<void> {
  return inTurn(async () => {
    await takeBack((file) => file.path === path);
    keep(files().filter((file) => file.path !== path || file.state === "added"));
  });
}

/** Forgets the files that were stopped or failed. */
export const clearFiles = () =>
  keep(files().filter((file) => file.state !== "waiting" && file.state !== "failed"));

/** A summary is asked for just after the transcript is ready. */
const SUMMARY_FOLLOWS_MS = 400;

async function checkSummary({ path, meeting }: ImportFile): Promise<void> {
  if (!meeting) return;
  const summary = await api.getSummary(meeting.id).catch(() => null);
  const kind = summary?.state.kind;
  patch(path, kind === "waiting" || kind === "writing" ? { summary: kind } : { state: "done" });
}

/** Notices which meetings are ready. */
function follow(): void {
  for (const file of files()) {
    if (file.state !== "added" || file.summary) continue;
    const job = jobOf(file, useJobs.getState().jobs);
    if (!job) {
      if (file.listed) patch(file.path, { state: "done" });
    } else if (isOpen(job)) {
      if (!file.listed) patch(file.path, { listed: true });
    } else if (job.state === "completed") {
      patch(file.path, { summary: "waiting" });
      setTimeout(() => void checkSummary(file), SUMMARY_FOLLOWS_MS);
    } else {
      // Its row among the meetings says what went wrong, and can try again.
      patch(file.path, { state: "done" });
    }
  }
}

/** Keeps the files up to date. Returns a cleanup function. */
export function followImports(): () => void {
  const subscriptions = [
    useJobs.subscribe(follow),
    on("summaries-changed", () => {
      for (const file of files()) if (file.state === "added" && file.summary) void checkSummary(file);
    }),
  ];
  return () => subscriptions.forEach((unsubscribe) => unsubscribe());
}
