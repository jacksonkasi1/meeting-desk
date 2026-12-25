import type { Cleaned, Meeting, SearchIndex, StorageKind, StorageReport } from "@/types";
import type { Commands } from "./backend";
import { bus } from "./bus";
import type { State } from "./state";
import { trashCommands } from "./commands-trash";

const MB = 1_000_000;
const DISK = 994_000 * MB;

const soundOf = (meeting: Meeting) => (meeting.audioState === "disposed" ? 0 : meeting.durationMs * 32);
const sum = (numbers: number[]) => numbers.reduce((all, n) => all + n, 0);
const inUse = ({ status }: Meeting) => ["recording", "queued", "processing"].includes(status);
const transcribed = (meeting: Meeting) => soundOf(meeting) > 0 && meeting.speakerCount > 0;
const canGo = (meeting: Meeting) => transcribed(meeting) && !inUse(meeting);

function indexOf(state: State): SearchIndex {
  const meetings = state.meetings.length;
  const indexed = Math.min(state.indexed, meetings);
  const usable = state.models.some((m) => m.descriptor.purpose === "search" && m.status.kind === "installed");
  const going = indexed < meetings ? "building" : "ready";
  return {
    bytes: indexed * 0.9 * MB,
    indexed,
    meetings,
    state: !state.settings.searchByMeaning ? "off" : usable ? going : "no_model",
  };
}

function report(state: State): StorageReport {
  const sounds = state.meetings.filter((m) => soundOf(m) > 0);
  const models = state.models.filter((m) => !m.descriptor.bundled && m.diskBytes > 0);
  return {
    diskBytes: DISK,
    freeBytes: state.info.freeBytes,
    audio: {
      bytes: sum(sounds.map(soundOf)),
      meetings: sounds.filter(canGo).length,
      kept: sounds.filter((m) => !canGo(m)).length,
    },
    text: {
      bytes: 0.4 * MB + state.meetings.length * 1.5 * MB,
      meetings: state.meetings.filter((m) => m.status !== "recording").length,
      quickNotes: state.quick.notes.length,
    },
    trash: { bytes: sum(state.trash.map((t) => soundOf(t.meeting))), meetings: state.trash.length },
    index: indexOf(state),
    models: models
      .map(({ descriptor: { id, name, purpose }, diskBytes, active }) => ({ id, name, purpose, bytes: diskBytes, active }))
      .sort((a, b) => b.bytes - a.bytes),
  };
}

const CLEAN: Record<StorageKind, (state: State) => Cleaned> = {
  audio: (state) => {
    const all = state.meetings.filter(transcribed);
    const gone = all.filter(canGo);
    for (const meeting of gone) meeting.audioState = "disposed";
    bus.emit("meetings-changed");
    return { done: gone.length, left: all.length - gone.length };
  },
  meetings: (state) => {
    const all = [...state.meetings];
    const gone = all.filter((m) => m.status !== "recording");
    for (const { id } of gone) trashCommands.trash_meeting?.(state, { id });
    return { done: gone.length, left: all.length - gone.length };
  },
  trash: (state) => {
    const done = state.trash.length;
    trashCommands.delete_trashed?.(state, { ids: state.trash.map((t) => t.meeting.id) });
    return { done, left: 0 };
  },
  index: (state) => {
    const done = indexOf(state).indexed;
    state.indexed = 0;
    state.settings.searchByMeaning = false;
    bus.emit("settings-changed");
    return { done, left: 0 };
  },
};

export const storageCommands: Commands = {
  storage_report: report,
  clean_storage: (state, { kind }) => CLEAN[kind as StorageKind](state),
};
