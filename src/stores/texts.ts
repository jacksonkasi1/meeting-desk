import type { MeetingPart } from "@/types";

/**
 * Names one text that a person writes: the id of a meeting for My thoughts,
 * and `summary:` before it for its summary. Everything about writing knows
 * only this, so that other texts can use the same editor.
 */
export type TextKey = string;

export type WrittenPart = Extract<MeetingPart, "notes" | "summary">;

const SUMMARY = "summary:";

export const summaryKey = (meetingId: string): TextKey => SUMMARY + meetingId;

export const textOf = (key: TextKey): { meetingId: string; part: WrittenPart } =>
  key.startsWith(SUMMARY)
    ? { meetingId: key.slice(SUMMARY.length), part: "summary" }
    : { meetingId: key, part: "notes" };

/** As a person knows it. */
export const TEXT_NAME: Record<WrittenPart, string> = { notes: "My thoughts", summary: "Summary" };
