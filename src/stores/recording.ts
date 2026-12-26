import { create } from "zustand";
import { LevelHistory } from "@/lib/level-history";
import { microphoneLevels, microphonesOf } from "@/lib/sources";
import { api } from "@/services/api";
import type { RecordingStatus, TrackLevel, TrackSource } from "@/types";

/** A track without its loudness. */
export type Track = Omit<TrackLevel, "rmsDb" | "peakDb">;

/**
 * What changes when a person or a device does something, and not with every
 * sample: a screen that shows this is drawn then, not ten times a second.
 * Time and loudness are read from `status` by the few parts that show them.
 */
export type SteadyStatus = Omit<RecordingStatus, "elapsedMs" | "levels" | "blocksWritten" | "freeBytes"> & {
  levels: Track[];
};

const steadyOf = ({ meetingId, title, language, sources, phase, muted, warnings, levels }: RecordingStatus): SteadyStatus => ({
  meetingId,
  title,
  language,
  sources,
  phase,
  muted,
  warnings,
  levels: levels.map(({ index, label, clipping, silent, connected }) => ({ index, label, clipping, silent, connected })),
});

interface RecordingState {
  status: RecordingStatus | null;
  /** The same object for as long as nothing in it changed. */
  steady: SteadyStatus | null;
  /** Mutated in place; `status` changes with every sample, so read it after. */
  history: LevelHistory;
  /** When these microphones began, if they have picked up nothing since. */
  soundlessSinceMs: number | null;
  apply: (status: RecordingStatus | null) => void;
  load: () => Promise<void>;
}

/** Long enough for people to start talking. */
const NO_SOUND_AFTER_MS = 5000;

const microphonesIn = (sources: TrackSource[] = []) => JSON.stringify(microphonesOf(sources));

/** Computer sound counts for nothing here: it must not hide a dead microphone. */
const soundless = (status: RecordingStatus | null, since: number | null): number | null =>
  !status || microphoneLevels(status.levels).some((level) => level.connected && !level.silent) ? null : since;

/** `steady` as text, to see whether the next one differs. */
let print = "";

export const useRecording = create<RecordingState>((set, get) => ({
  status: null,
  steady: null,
  history: new LevelHistory(),
  soundlessSinceMs: null,
  apply: (status) => {
    const before = get();
    const same = status !== null && status.meetingId === before.status?.meetingId;
    const history = same || status === null ? before.history : new LevelHistory();
    if (status?.phase === "recording") history.add(status.levels);
    const sameMicrophones =
      same && microphonesIn(status.sources) === microphonesIn(before.status?.sources);
    const since = sameMicrophones ? before.soundlessSinceMs : (status?.elapsedMs ?? null);
    const next = status && steadyOf(status);
    const nextPrint = next ? JSON.stringify(next) : "";
    const steady = nextPrint === print && before.steady ? before.steady : next;
    print = nextPrint;
    set({ status, steady, history, soundlessSinceMs: soundless(status, since) });
  },
  load: async () => {
    // Failing here only delays the first update; events follow.
    await api.recordingStatus().then(get().apply, () => undefined);
  },
}));

/** True when connected microphones have not picked up anything since they began. A muted one is meant to be silent. */
export const useNoSound = (): boolean =>
  useRecording(
    ({ status, soundlessSinceMs }) =>
      status?.phase === "recording" &&
      !status.muted &&
      soundlessSinceMs !== null &&
      microphoneLevels(status.levels).some((level) => level.connected) &&
      status.elapsedMs - soundlessSinceMs >= NO_SOUND_AFTER_MS,
  );
