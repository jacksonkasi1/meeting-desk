import type { Commands } from "./backend";
import { bus } from "./bus";
import { fail, found } from "./fail";

const OVER = ["completed", "failed", "cancelled"];

const told = () => {
  bus.emit("jobs-changed");
  bus.emit("meetings-changed");
};

export const trashCommands: Commands = {
  trash_meeting: (state, { id }) => {
    const meeting = found(state.meetings.find((m) => m.id === id));
    if (meeting.status === "recording") fail("invalid_state", "Stop the recording first.");
    for (const job of state.jobs.filter((j) => j.meetingId === id)) {
      if (!OVER.includes(job.state)) {
        Object.assign(job, { state: "cancelled", canRetry: true, progress: null, remainingMs: null });
        meeting.status = "cancelled";
      }
      state.trashedJobs.push(job);
    }
    state.jobs = state.jobs.filter((job) => job.meetingId !== id);
    state.meetings = state.meetings.filter((m) => m !== meeting);
    state.trash.unshift({ meeting, trashedAtMs: Date.now(), daysLeft: 30 });
    told();
    return null;
  },
  list_trash: (state) => structuredClone(state.trash),
  restore_meeting: (state, { id }) => {
    const { meeting } = found(state.trash.find((item) => item.meeting.id === id));
    state.trash = state.trash.filter((item) => item.meeting !== meeting);
    state.meetings.push(meeting);
    state.jobs.push(...state.trashedJobs.filter((job) => job.meetingId === id));
    state.trashedJobs = state.trashedJobs.filter((job) => job.meetingId !== id);
    told();
    return meeting;
  },
  delete_trashed: (state, { ids }) => {
    state.trash = state.trash.filter(({ meeting }) => !ids.includes(meeting.id));
    told();
    return null;
  },
  take_back_import: (state, { id }) => {
    const job = state.jobs.find((j) => j.meetingId === id);
    if (job && job.state !== "queued") return false;
    state.meetings = state.meetings.filter((m) => m.id !== id);
    told();
    return true;
  },
};
