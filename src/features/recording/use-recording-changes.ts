import { useRef, useState } from "react";
import { api, toAppError } from "@/services/api";
import { useRecording } from "@/stores/recording";
import type { AppError, RecordingStatus, TrackSource } from "@/types";

const NONE_LEFT: AppError = {
  code: "invalid_input",
  message: "A recording needs a microphone.",
  action: "Choose another one first.",
};

/**
 * Changes the running recording. The screen shows what the recorder reports, so
 * a change that fails leaves the old choice in place.
 */
export function useRecordingChanges() {
  const [error, setError] = useState<AppError | null>(null);
  // One at a time, so that quick clicks each build on the one before.
  const queue = useRef(Promise.resolve());

  const run = (change: () => Promise<RecordingStatus>) => {
    queue.current = queue.current.then(async () => {
      try {
        useRecording.getState().apply(await change());
        setError(null);
      } catch (cause) {
        setError(toAppError(cause));
      }
    });
  };

  return {
    error,
    setLanguage: (language: string | null) => run(() => api.setRecordingLanguage(language)),
    editSources: (edit: (sources: TrackSource[]) => TrackSource[]) =>
      run(async () => {
        const sources = edit(useRecording.getState().status?.sources ?? []);
        if (sources.length === 0) throw NONE_LEFT;
        return api.setRecordingSources(sources);
      }),
  };
}
