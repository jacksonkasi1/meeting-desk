import { useCallback } from "react";
import { useAction } from "@/hooks/use-action";
import { useOptionCommand } from "@/hooks/use-option-command";
import { api } from "@/services/api";
import { go, useNav } from "@/stores/nav";
import { type SteadyStatus, useRecording } from "@/stores/recording";

/** Pause, go on and stop, for the one control that offers them. */
export function useRecorder({ phase }: SteadyStatus) {
  const { busy, run } = useAction();
  const paused = phase === "paused";
  const stopping = phase === "stopping";
  const locked = busy || stopping;
  const togglePause = useCallback(
    () => void run(paused ? api.resumeRecording : api.pauseRecording),
    [run, paused],
  );
  useOptionCommand("P", !locked, togglePause);
  const stop = () =>
    void run(async () => {
      const meeting = await api.stopRecording();
      useRecording.getState().apply(null);
      // Whoever is reading something else stays there.
      if (useNav.getState().route.name === "recording") go({ name: "transcript", id: meeting.id });
    });
  return { paused, stopping, locked, togglePause, stop };
}
