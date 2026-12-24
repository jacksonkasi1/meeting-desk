import type { LibraryChange, MeetingSummary, SummaryBacklog, SummaryState } from "@/types";
import type { Commands } from "./backend";
import { bus } from "./bus";
import type { State } from "./state";
import { makePlan } from "./summaries";

export const summaryOf = (state: State, meetingId: string): MeetingSummary =>
  state.summaries.get(meetingId) ?? { meetingId, state: { kind: "idle" }, summary: null };

/** Changes a meeting's summary and announces it, as the backend does. */
export function setSummary(state: State, meetingId: string, change: Partial<MeetingSummary>): void {
  state.summaries.set(meetingId, { ...summaryOf(state, meetingId), ...change });
  bus.emit("summaries-changed");
}

const move = (state: State, meetingId: string, next: SummaryState) => {
  setSummary(state, meetingId, { state: next });
  return null;
};

export function setBacklog(state: State, backlog: SummaryBacklog): null {
  state.backlog = backlog;
  bus.emit("summaries-changed");
  return null;
}

function apply(state: State, { meetingId, newTitle, newFolder }: LibraryChange): void {
  const meeting = state.meetings.find((m) => m.id === meetingId);
  if (!meeting) return;
  if (newTitle) meeting.title = newTitle;
  if (!newFolder) return;
  let folder = state.folders.find((f) => f.name.toLowerCase() === newFolder.toLowerCase());
  if (!folder) state.folders.push((folder = { id: `f-${newFolder}`, name: newFolder }));
  meeting.folderId = folder.id;
}

export const summaryCommands: Commands = {
  get_summary: (state, { meetingId }) => summaryOf(state, meetingId),
  summarize_meeting: (state, { meetingId }) => move(state, meetingId, { kind: "waiting" }),
  cancel_summary: (state, { meetingId }) => move(state, meetingId, { kind: "idle" }),

  summary_backlog: (state) => ({ ...state.backlog }),
  summarize_all: (state) => setBacklog(state, { missing: 0, waiting: state.backlog.missing }),
  cancel_summarize_all: (state) => setBacklog(state, { missing: state.backlog.waiting, waiting: 0 }),

  plan_library: (state) =>
    state.scenario === "organise-slow"
      ? new Promise((_, reject) => {
          state.stopPlanning = () => reject({ code: "cancelled", message: "Cancelled.", action: null });
        })
      : state.scenario === "organise-nothing"
        ? { changes: [] }
        : makePlan(),
  cancel_library_plan: (state) => {
    state.stopPlanning?.();
    return null;
  },
  apply_library_plan: (state, { plan }) => {
    for (const change of plan.changes) apply(state, change);
    bus.emit("meetings-changed");
    return null;
  },
};
