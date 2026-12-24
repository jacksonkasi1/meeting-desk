import { on } from "@/services/api";
import { go, useNav } from "@/stores/nav";
import { useRecording } from "@/stores/recording";
import type { RecordingStatus } from "@/types";

/** Leaves the recording screen when a recording ends, however it was stopped. */
function onRecordingStatus(status: RecordingStatus | null): void {
  const ended = status === null ? useRecording.getState().status : null;
  useRecording.getState().apply(status);
  if (ended && useNav.getState().route.name === "recording") {
    go({ name: "transcript", id: ended.meetingId });
  }
}

/** Keeps the state of the recording current. Returns a cleanup function. */
export function followRecording(): () => void {
  void useRecording.getState().load();
  return on("recording-status", onRecordingStatus);
}
