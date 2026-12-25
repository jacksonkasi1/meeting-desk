import { useEffect } from "react";
import { useFilters } from "@/features/meetings/filters";
import { useFolder } from "@/stores/folders";
import { useLibrary } from "@/stores/library";
import { type Route, useNav } from "@/stores/nav";
import { useRecording } from "@/stores/recording";

const TITLES: Record<Exclude<Route["name"], "transcript">, string> = {
  meetings: "Meetings",
  recording: "Recording",
  assistant: "Ask",
  queue: "In progress",
  dictations: "Dictations",
  trash: "Trash",
  models: "AI Models",
  settings: "Settings",
};

/** What the open page is called in the top bar. */
export function usePageTitle(): string {
  const route = useNav((s) => s.route);
  const folder = useFolder(useFilters((s) => s.folderId));
  const recording = useRecording((s) => s.status?.title);
  const meeting = useLibrary((s) =>
    route.name === "transcript" ? s.meetings?.find((m) => m.id === route.id)?.title : undefined,
  );
  // The list of all meetings knows the name, once something has asked for it.
  const unnamed = route.name === "transcript" && meeting === undefined;
  useEffect(() => {
    if (unnamed) void useLibrary.getState().load();
  }, [unnamed, route]);
  if (route.name === "transcript") return meeting ?? "Meeting";
  if (route.name === "recording" && recording) return recording;
  if (route.name === "meetings" && folder) return folder.name;
  return TITLES[route.name];
}
