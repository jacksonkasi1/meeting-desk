import { plural } from "@/lib/format";
import type { Cleaned, SearchIndex, StorageKind, StorageReport } from "@/types";

/** Everything that takes space. A person cleans models one by one. */
export type StoragePart = StorageKind | "models";

export interface StorageShare {
  id: StoragePart;
  name: string;
  /** The same on the bar and in the list. */
  color: string;
  bytes: number;
  /** One line on what is in it. */
  detail: string;
}

const NAMES: Record<StoragePart, { name: string; color: string }> = {
  audio: { name: "Recordings", color: "bg-storage-audio" },
  meetings: { name: "Meetings and notes", color: "bg-storage-text" },
  index: { name: "Search index", color: "bg-storage-index" },
  models: { name: "AI models", color: "bg-storage-models" },
  trash: { name: "Trash", color: "bg-storage-trash" },
};

/** After how many: the sound is the only record of what was said, or is in use. */
export const areKept = (count: number) =>
  `without a finished transcript ${count === 1 ? "is" : "are"} kept.`;

function audioDetail({ audio: { meetings, kept } }: StorageReport): string {
  if (meetings + kept === 0) return "No recordings";
  const all = plural(meetings + kept, "recording");
  return kept > 0 ? `${all}. ${kept.toLocaleString()} ${areKept(kept)}` : all;
}

function textDetail({ text: { meetings, quickNotes } }: StorageReport): string {
  const parts = [
    ...(meetings > 0 ? [plural(meetings, "meeting")] : []),
    ...(quickNotes > 0 ? [plural(quickNotes, "quick note")] : []),
  ];
  return parts.join(" and ") || "No meetings";
}

function indexDetail({ indexed, state }: SearchIndex): string {
  if (indexed === 0) return "Nothing in it yet";
  const all = plural(indexed, "meeting");
  return state === "off" ? `${all}. Not used while search by meaning is off.` : all;
}

function detailOf(id: StoragePart, report: StorageReport): string {
  switch (id) {
    case "audio":
      return audioDetail(report);
    case "meetings":
      return textDetail(report);
    case "index":
      return indexDetail(report.index);
    case "models":
      return report.models.length > 0 ? plural(report.models.length, "model") : "No models";
    case "trash":
      return report.trash.meetings > 0 ? plural(report.trash.meetings, "deleted meeting") : "Empty";
  }
}

/** In the order of the bar and the list, whatever their size. */
export function storageShares(report: StorageReport): StorageShare[] {
  const sizes: [StoragePart, number][] = [
    ["audio", report.audio.bytes],
    ["meetings", report.text.bytes],
    ["index", report.index.bytes],
    ["models", report.models.reduce((sum, model) => sum + model.bytes, 0)],
    ["trash", report.trash.bytes],
  ];
  return sizes.map(([id, bytes]) => ({ id, bytes, detail: detailOf(id, report), ...NAMES[id] }));
}

/** Whether there is anything of this kind to clean. */
export function canClean(kind: StorageKind, { audio, text, trash, index }: StorageReport): boolean {
  switch (kind) {
    case "audio":
      return audio.meetings > 0;
    case "meetings":
      return text.meetings > 0;
    case "trash":
      return trash.meetings > 0;
    case "index":
      return index.indexed > 0 || index.bytes > 0;
  }
}

/** The state in words. Without its model it needs more than a line. */
export function indexState({ state, indexed, meetings }: SearchIndex): string {
  switch (state) {
    case "off":
      return "Off";
    case "no_model":
      return "Needs the search model";
    case "building":
      return `${indexed.toLocaleString()} of ${plural(meetings, "meeting")} so far`;
    case "ready":
      return "Up to date";
  }
}

const DONE: Record<Exclude<StorageKind, "index">, (count: number) => string> = {
  audio: (count) => `Deleted ${plural(count, "recording")}`,
  meetings: (count) => `Moved ${plural(count, "meeting")} to the Trash`,
  trash: (count) => `Deleted ${plural(count, "meeting")} for good`,
};

/** What came of it, with those that stayed. */
export function cleanedSentence(kind: StorageKind, { done, left }: Cleaned): string {
  if (kind === "index") return "Deleted the search index";
  const first = done > 0 ? DONE[kind](done) : "Nothing was deleted";
  if (left === 0) return first;
  return `${first}. ${left.toLocaleString()} ${left === 1 ? "was" : "were"} left, in use or not removable now.`;
}
