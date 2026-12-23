import { create } from "zustand";
import { LevelHistory } from "@/lib/level-history";
import { api } from "@/services/api";
import type { RecordingStatus } from "@/types";

interface RecordingState {
  status: RecordingStatus | null;
  /** Mutated in place; `status` changes with every sample, so read it after. */
  history: LevelHistory;
  /** When these microphones began, if they have picked up nothing since. */
  soundlessSinceMs: number | null;
  apply: (status: RecordingStatus | null) => void;
  load: () => Promise<void>;
}

/** Long enough for people to start talking. */
const NO_SOUND_AFTER_MS = 5000;

const soundless = (status: RecordingStatus | null, since: number | null): number | null =>
  !status || status.levels.some((level) => level.connected && !level.silent) ? null : since;

export const useRecording = create<RecordingState>((set, get) => ({
  status: null,
  history: new LevelHistory(),
  soundlessSinceMs: null,
  apply: (status) => {
    const before = get();
    const same = status !== null && status.meetingId === before.status?.meetingId;
    const history = same || status === null ? before.history : new LevelHistory();
    if (status?.phase === "recording") history.add(status.levels);
    const sameMicrophones =
      same && JSON.stringify(status.sources) === JSON.stringify(before.status?.sources);
    const since = sameMicrophones ? before.soundlessSinceMs : (status?.elapsedMs ?? null);
    set({ status, history, soundlessSinceMs: soundless(status, since) });
  },
  load: async () => {
    // Failing here only delays the first update; events follow.
    await api.recordingStatus().then(get().apply, () => undefined);
  },
}));

/** True when connected microphones have not picked up anything since they began. */
export const useNoSound = (): boolean =>
  useRecording(
    ({ status, soundlessSinceMs }) =>
      status?.phase === "recording" &&
      soundlessSinceMs !== null &&
      status.levels.some((level) => level.connected) &&
      status.elapsedMs - soundlessSinceMs >= NO_SOUND_AFTER_MS,
  );
