import { openRoute } from "@/app/open-route";
import { coalesce } from "@/lib/coalesce";
import { api, on } from "@/services/api";
import { followAssistant } from "@/stores/assistant";
import { useFolders } from "@/stores/folders";
import { useJobs } from "@/stores/jobs";
import { useModels } from "@/stores/models";
import { followImports } from "@/stores/imports";
import { followRecording } from "@/stores/follow-recording";
import { followFullScreen } from "@/stores/full-screen";
import { followClaims } from "@/stores/notes";
import { useSettings } from "@/stores/settings";
import { notifyError } from "@/stores/toasts";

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
    followRecording(),
    on("notice", notifyError),
    on("navigate", openRoute),
    followImports(),
    followAssistant(),
    followClaims(),
    followFullScreen(),
  ];
  // Such as a recording recovered while the app was starting.
  void api.earlyNotices().then((notices) => notices.forEach(notifyError));
  void settings();
  void jobs();
  void folders();
  void models();
  return () => subscriptions.forEach((unsubscribe) => unsubscribe());
}
