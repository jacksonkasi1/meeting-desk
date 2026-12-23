import { useRef, useState } from "react";
import { isComputer, microphonesOf, withMicrophones } from "@/lib/sources";
import { api, toAppError } from "@/services/api";
import { useRecording } from "@/stores/recording";
import type { AppError, RecordingStatus, TrackSource } from "@/types";

const NONE_LEFT: AppError = {
  code: "invalid_input",
  message: "A recording needs a microphone.",
  action: "Choose another one first.",
};

type Edit = (sources: TrackSource[]) => TrackSource[];

export type RecordingChanges = ReturnType<typeof useRecordingChanges>;

/**
 * Changes the running recording. The screen shows what the recorder reports, so
 * a change that fails leaves the old choice in place.
 */
export function useRecordingChanges() {
  const [error, setError] = useState<AppError | null>(null);
  // One at a time, so that quick clicks each build on the one before.
  const queue = useRef(Promise.resolve());

  const run = (change: () => Promise<RecordingStatus>): Promise<void> => {
    queue.current = queue.current.then(async () => {
      try {
        useRecording.getState().apply(await change());
        setError(null);
      } catch (cause) {
        setError(toAppError(cause));
      }
    });
    return queue.current;
  };

  const editSources = (edit: Edit) =>
    run(async () => {
      const devices = await api.listInputDevices();
      // A microphone that was unplugged cannot be opened again.
      const sources = edit(useRecording.getState().status?.sources ?? []).filter(
        (s) => isComputer(s) || devices.some((d) => d.id === s.deviceId),
      );
      if (microphonesOf(sources).length === 0) throw NONE_LEFT;
      return api.setRecordingSources(sources);
    });

  return {
    error,
    setLanguage: (language: string | null) => run(() => api.setRecordingLanguage(language)),
    editSources,
    /** Leaves the computer sound as it is. */
    editMicrophones: (edit: Edit) =>
      editSources((sources) => withMicrophones(sources, edit(microphonesOf(sources)))),
  };
}
