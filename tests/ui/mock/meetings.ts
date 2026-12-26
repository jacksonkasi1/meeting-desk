import type { AppError, Job, Meeting, MeetingStatus } from "@/types";

const MIN = 60_000;
const DAY = 86_400_000;

/** A time of day `days` ago, so groups are the same whenever tests run. */
export function at(days: number, hour: number, minute = 0): number {
  const date = new Date();
  date.setHours(hour, minute, 0, 0);
  return date.getTime() - days * DAY;
}

function meeting(
  id: string,
  title: string,
  createdAtMs: number,
  minutes: number,
  speakerCount: number,
  status: MeetingStatus,
  rest: Partial<Meeting> = {},
): Meeting {
  return {
    id,
    title,
    origin: "recorded",
    sourceName: null,
    createdAtMs,
    durationMs: minutes * MIN,
    status,
    audioState: "available",
    language: null,
    expectedSpeakers: null,
    speakerCount,
    trackCount: 1,
    speechModel: speakerCount ? "whisper-large-v3" : null,
    speakerModel: speakerCount ? "pyannote-segmentation-3.0-wespeaker" : null,
    folderId: null,
    ...rest,
  };
}

export const makeMeetings = (): Meeting[] => [
  meeting("m-review", "Vendor onboarding review", at(0, 0, 40), 48, 4, "needs_review", { trackCount: 2, folderId: "f-risk" }),
  meeting("m-processing", "Quarterly risk committee", at(0, 0, 30), 72, 0, "processing"),
  meeting("m-queued", "Hiring panel, platform engineer", at(0, 0, 20), 35, 0, "queued"),
  meeting("m-ready", "Weekly operations sync", at(1, 16, 15), 27, 3, "ready"),
  meeting("m-failed", "Customer interview, Coimbatore branch", at(1, 11), 41, 0, "failed", { language: "ta" }),
  meeting("m-long", "All-day strategy workshop with the regional leadership team and external advisers", at(3, 9, 30), 412, 9, "needs_review"),
  meeting("m-done", "Incident review", at(4, 14), 33, 5, "completed", { audioState: "disposed" }),
  meeting("m-cancelled", "Design critique", at(5, 10, 30), 52, 0, "cancelled"),
  meeting("m-interrupted", "Audit preparation", at(6, 17), 18, 0, "interrupted"),
  meeting("m-keylost", "Compensation discussion", at(12, 12), 24, 0, "interrupted", { audioState: "key_lost" }),
  meeting("m-stuck", "Legal briefing", at(20, 15, 45), 58, 2, "completed", { audioState: "disposal_failed" }),
  meeting("m-silent", "Room test", at(31, 9), 2, 0, "ready", { origin: "imported", sourceName: "room.m4a" }),
];

function job(
  id: string,
  owner: Meeting | undefined,
  state: Job["state"],
  rest: Partial<Job> = {},
): Job {
  if (!owner) throw new Error(`No meeting for ${id}`);
  return {
    id,
    meetingId: owner.id,
    meetingTitle: owner.title,
    audioMs: owner.durationMs,
    state,
    progress: null,
    elapsedMs: 0,
    remainingMs: null,
    attempt: 1,
    error: null,
    canRetry: false,
    createdAtMs: owner.createdAtMs + owner.durationMs,
    waitsFor: null,
    ...rest,
  };
}

const memory: AppError = {
  code: "insufficient_memory",
  message: "There wasn't enough free memory to load the speech model.",
  action: "Close other apps, or choose a smaller model in AI Models.",
};
const missing: AppError = {
  code: "model_missing",
  message: "The speech model is not installed.",
  action: "Install it in AI Models, then retry.",
};

export function makeJobs(meetings: Meeting[]): Job[] {
  const of = (id: string) => meetings.find((m) => m.id === id);
  return [
    job("j-processing", of("m-processing"), "transcribing", {
      progress: 0.42,
      elapsedMs: 6.5 * MIN,
      remainingMs: 9 * MIN,
    }),
    job("j-queued", of("m-queued"), "queued"),
    job("j-review", of("m-review"), "completed", { progress: 1, elapsedMs: 7 * MIN }),
    job("j-failed", of("m-failed"), "failed", { error: memory, canRetry: true, attempt: 2, elapsedMs: MIN }),
    job("j-cancelled", of("m-cancelled"), "cancelled", { canRetry: true, elapsedMs: 2 * MIN }),
    job("j-interrupted", of("m-interrupted"), "interrupted", { error: missing, canRetry: true }),
  ];
}
