import { openRoute } from "@/app/open-route";
import { coalesce } from "@/lib/coalesce";
import { api, on } from "@/services/api";
import { followAssistant } from "@/stores/assistant";
import { useFolders } from "@/stores/folders";
import { useJobs } from "@/stores/jobs";
import { useModels } from "@/stores/models";
import { followImports } from "@/stores/imports";
import { go, useNav } from "@/stores/nav";
import { useRecording } from "@/stores/recording";
import { useSettings } from "@/stores/settings";
import { notifyError } from "@/stores/toasts";
import type { RecordingStatus } from "@/types";

/** Leaves the recording screen when a recording ends, however it was stopped. */
function onRecordingStatus(status: RecordingStatus | null): void {
  const ended = status === null ? useRecording.getState().status : null;
  useRecording.getState().apply(status);
  if (ended && useNav.getState().route.name === "recording") {
    go({ name: "transcript", id: ended.meetingId });
  }
}

/** Loads the shared state and keeps it current. Returns a cleanup function. */
export function connect(): () => void {
  const jobs = coalesce(useJobs.getState().load);
  const folders = coalesce(useFolders.getState().load);
  const models = coalesce(useModels.getState().load);
  const settings = coalesce(useSettings.getState().load);

  const subscriptions = [
    on("jobs-changed", () => void jobs()),
    // Meetings move between folders, and each folder counts its own.
    on("meetings-changed", () => void folders()),
    on("models-changed", () => void models()),
    on("settings-changed", () => void settings()),
    on("recording-status", onRecordingStatus),
    on("notice", notifyError),
    on("navigate", openRoute),
    followImports(),
    followAssistant(),
  ];
  // Such as a recording recovered while the app was starting.
  void api.earlyNotices().then((notices) => notices.forEach(notifyError));
  void settings();
  void jobs();
  void folders();
  void models();
  void useRecording.getState().load();
  return () => subscriptions.forEach((unsubscribe) => unsubscribe());
}
