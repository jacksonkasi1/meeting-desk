import { chooseAudio } from "@/features/import/receive";
import { useFilters } from "@/features/meetings/filters";
import { useAssistant } from "@/stores/assistant-state";
import { go, startRecording, useNav } from "@/stores/nav";
import type { AppPlace, AssistantSource } from "@/types";

/** The conversation goes on beside the page it leads to. */
function besidePage(): void {
  if (useNav.getState().route.name === "assistant") useAssistant.setState({ open: true });
}

export function openSource({ meetingId, part, segmentId }: AssistantSource): void {
  besidePage();
  go({ name: "transcript", id: meetingId, part, ...(segmentId && { segmentId }) });
}

export function openPlace(place: AppPlace): void {
  if (place.kind === "import") {
    void chooseAudio();
    return;
  }
  besidePage();
  if (place.kind === "meeting") {
    const { meeting, part, segmentId } = place;
    go({
      name: "transcript",
      id: meeting.meetingId,
      ...(part && { part }),
      ...(segmentId && { segmentId }),
    });
  } else if (place.kind === "folder") {
    useFilters.getState().show("folders", place.id);
    go({ name: "meetings" });
  } else if (place.kind === "recording") startRecording();
  else go({ name: place.kind });
}
