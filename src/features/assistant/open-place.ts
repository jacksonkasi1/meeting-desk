import { chooseAudio } from "@/features/import/receive";
import { useFilters } from "@/features/meetings/filters";
import { useAssistant } from "@/stores/assistant-state";
import { go, goToMeeting, startRecording, useNav } from "@/stores/nav";
import type { AppPlace, AssistantSource } from "@/types";

/** The conversation goes on beside the page it leads to. */
function besidePage(): void {
  if (useNav.getState().route.name === "assistant") useAssistant.setState({ open: true });
}

export function openSource({ meetingId, part, segmentId, startMs }: AssistantSource): void {
  besidePage();
  goToMeeting(meetingId, { part, segmentId, startMs });
}

export function openPlace(place: AppPlace): void {
  if (place.kind === "import") {
    void chooseAudio();
    return;
  }
  besidePage();
  if (place.kind === "meeting") {
    goToMeeting(place.meeting.meetingId, place);
  } else if (place.kind === "folder") {
    useFilters.getState().show("folders", place.id);
    go({ name: "meetings" });
  } else if (place.kind === "recording") startRecording();
  else go({ name: place.kind });
}
