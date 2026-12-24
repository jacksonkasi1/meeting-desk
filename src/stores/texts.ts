import type { MeetingPart } from "@/types";

/**
 * Names one text that a person writes: the id of a meeting for My thoughts,
 * `summary:` before it for its summary, and `quick:` before the id of a quick
 * note. Everything about writing knows only this, so that other texts can use
 * the same editor.
 */
export type TextKey = string;

export type WrittenPart = Extract<MeetingPart, "notes" | "summary"> | "quick";

type TextOwner =
  | { part: Exclude<WrittenPart, "quick">; id: string; meetingId: string }
  /** A quick note stands on its own, also when it was added to a meeting. */
  | { part: "quick"; id: string; meetingId: null };

const SUMMARY = "summary:";
const QUICK = "quick:";

export const summaryKey = (meetingId: string): TextKey => SUMMARY + meetingId;
export const quickKey = (noteId: string): TextKey => QUICK + noteId;

export function textOf(key: TextKey): TextOwner {
  if (key.startsWith(QUICK)) return { part: "quick", id: key.slice(QUICK.length), meetingId: null };
  const part = key.startsWith(SUMMARY) ? "summary" : "notes";
  const id = part === "summary" ? key.slice(SUMMARY.length) : key;
  return { part, id, meetingId: id };
}

/** Pictures and files are kept with these. A summary is words alone. */
export const takesFiles = (key: TextKey): boolean => textOf(key).part !== "summary";

/** Several windows can show it, so one of them at a time may write it. */
export const isShared = (key: TextKey): boolean => textOf(key).part !== "summary";

/** As a person knows it. */
export const TEXT_NAME: Record<WrittenPart, string> = {
  notes: "My thoughts",
  summary: "Summary",
  quick: "Note",
};
