import type { MeetingPart } from "@/types";
import type { TalkPlace } from "./talk-place";

interface Handoff {
  view: MeetingPart;
  place: TalkPlace | null;
}

const pending = new Map<string, Handoff>();

/** Remembers where the person was when a recording stops, so the meeting opens in the same spot. */
export const saveWorkspaceHandoff = (meetingId: string, handoff: Handoff): void =>
  void pending.set(meetingId, handoff);

export const peekWorkspaceHandoff = (meetingId: string): Handoff | null => pending.get(meetingId) ?? null;

/** Opening the meeting another time starts as usual. */
export const dropWorkspaceHandoff = (meetingId: string): void => void pending.delete(meetingId);
