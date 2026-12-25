import { useEffect, useState } from "react";
import { useAssistantFocus } from "@/stores/assistant-focus";
import { useNav } from "@/stores/nav";
import type { MeetingPart, MeetingSummary, Summary, Transcript } from "@/types";
import { peekWorkspaceHandoff } from "./workspace-handoff";

export type MeetingView = MeetingPart;

export interface ViewTab {
  id: MeetingView;
  label: string;
}

const SUMMARY: ViewTab = { id: "summary", label: "Summary" };
const NOTES: ViewTab = { id: "notes", label: "My notes" };
const TRANSCRIPT: ViewTab = { id: "transcript", label: "Transcript" };

/** A finished meeting is read from its summary down to its words. */
export const VIEWS: ViewTab[] = [SUMMARY, NOTES, TRANSCRIPT];

/** While it is recorded a person writes and reads along; the summary comes after. */
export const WHILE_RECORDING: ViewTab[] = [NOTES, TRANSCRIPT, SUMMARY];

/** The place in a meeting a link leads to. */
export interface MeetingTarget {
  id: string;
  part?: MeetingPart;
  segmentId?: string;
}

/** A new object for every link followed, so the same one works twice. */
export const useTarget = (meetingId: string): MeetingTarget | null =>
  useNav((s) => (s.route.name === "transcript" && s.route.id === meetingId ? s.route : null));

/** As the search of all meetings compares: without case and accents. */
const plain = (text: string) => text.normalize("NFKD").replace(/\p{M}/gu, "").toLowerCase();

function targetView(transcript: Transcript, target: MeetingTarget | null): MeetingView | null {
  if (target?.segmentId) return "transcript";
  // Without words there is no summary to show either.
  if (target?.part === "summary" && transcript.segments.length === 0) return "transcript";
  return target?.part ?? null;
}

const wordsOf = ({ overview, keyPoints, decisions, actions }: Summary) =>
  [overview, ...keyPoints, ...decisions, ...actions.map(({ text, owner }) => `${text} ${owner ?? ""}`)].join("\n");

/** Where the words are that a person searched for, else the summary when there is one. */
function firstView(transcript: Transcript, summary: Summary | null, find?: string): MeetingView {
  const wanted = plain(find?.trim() ?? "");
  const spoken = transcript.segments.length > 0;
  if (!wanted || (summary && plain(wordsOf(summary)).includes(wanted))) {
    return spoken && summary ? "summary" : "transcript";
  }
  return transcript.segments.some(({ text }) => plain(text).includes(wanted)) ? "transcript" : "notes";
}

/**
 * Which side of a meeting shows. It is chosen once, when the meeting opens;
 * after that only a person changes it, or a link they follow. Null until `ready`.
 */
export function useView(
  ready: boolean,
  transcript: Transcript | null,
  summary: MeetingSummary | null,
  find: string | undefined,
  target: MeetingTarget | null,
) {
  const [view, setView] = useState<MeetingView | null>(null);
  const [followed, setFollowed] = useState<MeetingTarget | null>(null);
  if (transcript && (ready || targetView(transcript, target)) && target !== followed) {
    setFollowed(target);
    const handoff = peekWorkspaceHandoff(transcript.meeting.id);
    const next = targetView(transcript, target) ?? view ?? handoff?.view ?? null;
    setView(next ?? firstView(transcript, summary?.summary ?? null, find));
  }
  return [view, setView] as const;
}

/** Tells the Assistant what "this" is while a meeting is on the screen. */
export function useReportView(meetingId: string, title: string | undefined, view: MeetingView | null): void {
  const { look, leave } = useAssistantFocus.getState();
  useEffect(() => {
    if (title !== undefined && view) look(meetingId, title, view);
  }, [look, meetingId, title, view]);
  useEffect(() => () => leave(meetingId), [leave, meetingId]);
}
