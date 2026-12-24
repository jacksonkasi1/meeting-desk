import { notesText, toBlocks } from "@/lib/note-blocks";
import type { Job, MeetingListItem, MeetingQuery } from "@/types";
import { makeMeetings } from "./meetings";
import type { Commands } from "./backend";
import { bus } from "./bus";
import { fail, found } from "./fail";
import { type State, transcriptOf } from "./state";

const meetingOf = (state: State, id: string) => found(state.meetings.find((m) => m.id === id));
const jobOf = (state: State, id: string) => found(state.jobs.find((j) => j.id === id));

function match(state: State, id: string, text: string) {
  const segments = transcriptOf(state, id)?.segments ?? [];
  const notes = notesText(toBlocks(state.notes.get(id))).split("\n").map((line) => ({ text: line }));
  const hits = [...segments, ...notes].filter((s) => s.text.toLowerCase().includes(text));
  return { matchCount: hits.length, matchExcerpt: hits[0]?.text ?? null };
}

function list(state: State, query: MeetingQuery): MeetingListItem[] {
  const text = query.text?.toLowerCase();
  return state.meetings
    .filter((m) => !query.statuses.length || query.statuses.includes(m.status))
    .filter((m) => query.folderId === null || m.folderId === query.folderId)
    .filter((m) => query.fromMs === null || m.createdAtMs >= query.fromMs)
    .map((meeting) => ({
      meeting,
      job: state.jobs.find((j) => j.meetingId === meeting.id) ?? null,
      ...(text ? match(state, meeting.id, text) : { matchCount: 0, matchExcerpt: null }),
    }))
    .filter(
      (item) => !text || item.matchCount > 0 || item.meeting.title.toLowerCase().includes(text),
    );
}

export function enqueue(state: State, meetingId: string): void {
  const meeting = meetingOf(state, meetingId);
  const job: Job = {
    id: `j-${meetingId}-${state.jobs.length}`,
    meetingId,
    meetingTitle: meeting.title,
    audioMs: meeting.durationMs,
    state: "queued",
    progress: null,
    elapsedMs: 0,
    remainingMs: null,
    attempt: 1,
    error: null,
    canRetry: false,
    createdAtMs: Date.now(),
  };
  state.jobs.push(job);
  meeting.status = "queued";
  bus.emit("jobs-changed");
  bus.emit("meetings-changed");
}

export const meetingCommands: Commands = {
  list_meetings: (state, { query }) => list(state, query),
  rename_meeting: (state, { id, title }) => {
    const live = state.recording;
    if (live && live.meetingId === id) {
      live.title = title;
      bus.emit("recording-status", live);
      return null;
    }
    meetingOf(state, id).title = title;
    bus.emit("meetings-changed");
    return null;
  },
  delete_meeting: (state, { id }) => {
    state.meetings.splice(state.meetings.indexOf(meetingOf(state, id)), 1);
    bus.emit("meetings-changed");
    return null;
  },
  finish_review: (state, { id }) => {
    const meeting = meetingOf(state, id);
    meeting.status = "completed";
    if (state.settings.retention === "after_review") meeting.audioState = "disposed";
    bus.emit("meetings-changed");
    return meeting;
  },
  pick_audio_files: () => ["/Users/me/Interviews/site-visit.m4a", "/Users/me/Interviews/follow-up.wav"],
  import_audio: (state, { path }) => {
    const id = `m-import-${state.meetings.length}`;
    state.meetings.push({
      ...(makeMeetings()[0] ?? fail("internal", "Nothing to copy.")),
      id,
      title: String(path).split("/").pop()?.replace(/\.\w+$/, "") ?? id,
      origin: "imported",
      status: "queued",
      folderId: null,
      createdAtMs: Date.now(),
      speakerCount: 0,
    });
    enqueue(state, id);
    return meetingOf(state, id);
  },
  list_jobs: (state) => state.jobs,
  cancel_job: (state, { id }) => {
    const job = jobOf(state, id);
    Object.assign(job, { state: "cancelled", canRetry: true, progress: null, remainingMs: null });
    meetingOf(state, job.meetingId).status = "cancelled";
    bus.emit("jobs-changed");
    bus.emit("meetings-changed");
    return null;
  },
  retry_job: (state, { id }) => {
    const job = jobOf(state, id);
    Object.assign(job, { state: "queued", canRetry: false, error: null, attempt: job.attempt + 1 });
    meetingOf(state, job.meetingId).status = "queued";
    bus.emit("jobs-changed");
    bus.emit("meetings-changed");
    return null;
  },
  transcribe_again: (state, { meetingId }) => {
    enqueue(state, meetingId);
    return null;
  },
};
