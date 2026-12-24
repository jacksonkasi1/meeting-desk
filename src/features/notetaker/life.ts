import type { SmallWindowLife } from "@/app/small-bootstrap";
import { type Route, startRecording, useNav } from "@/stores/nav";
import { useRecording } from "@/stores/recording";
import { useStarting } from "@/stores/starting";

/** Clicking the button or the shortcut means to record, unless a recording runs. */
async function open(): Promise<void> {
  await useRecording.getState().load();
  if (useRecording.getState().status) useNav.setState({ route: { name: "recording" } });
  else startRecording();
}

/** The recording, and the meeting it has become. */
function showsHere(route: Route): boolean {
  if (route.name === "recording") return true;
  if (route.name !== "transcript") return false;
  const { route: now } = useNav.getState();
  const recorded = now.name === "recording" ? useRecording.getState().status?.meetingId : null;
  // Once it has stopped, the status is gone before its page opens.
  return now.name === "recording" ? !recorded || recorded === route.id : now.name === "transcript" && now.id === route.id;
}

export const LIFE: SmallWindowLife = {
  onOpen: () => void open(),
  // A start that still waits for macOS is not wanted any more.
  onClose: () => {
    if (useStarting.getState().phase !== "idle") useNav.setState({ route: { name: "meetings" } });
  },
  showsHere,
};
