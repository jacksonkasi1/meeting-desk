import { go } from "@/stores/nav";
import type { Meeting } from "@/types";

export const openMeeting = (meeting: Meeting) =>
  go(meeting.status === "recording" ? { name: "recording" } : { name: "transcript", id: meeting.id });
