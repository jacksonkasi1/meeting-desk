import { api } from "@/services/api";
import { type SteadyStatus, useRecording } from "@/stores/recording";
import { attempt } from "@/stores/toasts";

/** What the button does next, by whether the microphone is muted now. */
export const muteLabel = (muted: boolean): string => (muted ? "Unmute microphone" : "Mute microphone");

/**
 * The microphone of a recording, on or muted. Muted, silence is recorded in
 * its place and what the Mac plays goes on being recorded. A recording that
 * is paused remembers it.
 */
export function useMute({ muted }: Pick<SteadyStatus, "muted">) {
  const toggleMute = () =>
    void attempt(async () => useRecording.getState().apply(await api.setRecordingMuted(!muted)));
  return { muted, toggleMute };
}
