import type {
  AudioState,
  Job,
  JobState,
  JobWait,
  Meeting,
  MeetingStatus,
  RecordingPhase,
  ReviewReason,
  RetentionPolicy,
} from "@/types";

export const STATUS_LABEL: Record<MeetingStatus, string> = {
  recording: "Recording",
  queued: "Waiting",
  processing: "Transcribing",
  ready: "Ready",
  needs_review: "Needs review",
  completed: "Reviewed",
  failed: "Failed",
  cancelled: "Cancelled",
  interrupted: "Interrupted",
};

export const PHASE_LABEL: Record<RecordingPhase, string> = {
  recording: "Recording",
  paused: "Paused",
  stopping: "Saving",
};

export const JOB_LABEL: Record<JobState, string> = {
  queued: "Waiting to start",
  preparing: "Preparing audio",
  transcribing: "Transcribing",
  identifying_speakers: "Identifying speakers",
  aligning: "Matching words to speakers",
  completed: "Completed",
  failed: "Failed",
  cancelled: "Cancelled",
  interrupted: "Interrupted",
};

/** What a waiting job waits for, when it is not the meetings before it. */
export const WAIT_LABEL: Record<JobWait, string> = {
  dictation: "Waiting while you dictate",
  recording: "Waiting for the recording to end",
};

/** The same in a sentence, with what comes of it. */
export const WAIT_NOTE: Record<JobWait, string> = {
  dictation: "It goes on a few seconds after you stop dictating. What is already written is kept.",
  recording: "It starts once the recording has ended.",
};

/** What a job is doing, or why it is not doing anything yet. */
export const jobLabel = (job: Job): string =>
  job.state === "queued" && job.waitsFor ? WAIT_LABEL[job.waitsFor] : JOB_LABEL[job.state];

export const REVIEW_LABEL: Record<ReviewReason, string> = {
  overlap: "People spoke at the same time",
  uncertain_speaker: "Speaker is uncertain",
  low_confidence: "Words may be wrong",
  possible_duplicate: "May repeat another microphone",
  audio_gap: "Audio is missing near here",
  manual: "Flagged by you",
};

export const AUDIO_LABEL: Record<AudioState, string> = {
  available: "Audio available",
  disposed: "Audio removed",
  disposal_failed: "Audio not fully removed",
  key_lost: "Audio can't be unlocked",
};

export const RETENTION_LABEL: Record<RetentionPolicy, string> = {
  after_transcription: "After transcription",
  after_review: "After you finish review",
  after_seven_days: "After 7 days",
  after_thirty_days: "After 30 days",
  keep: "Keep until I delete it",
};

const OPEN: JobState[] = ["queued", "preparing", "transcribing", "identifying_speakers", "aligning"];

export const isOpen = (job: Job): boolean => OPEN.includes(job.state);
export const isRunning = (job: Job): boolean => isOpen(job) && job.state !== "queued";

export function canFinishReview(meeting: Meeting): boolean {
  return meeting.status === "ready" || meeting.status === "needs_review";
}

/** The backend stops a transcription before deleting, but not a recording. */
export function canDelete(meeting: Meeting): boolean {
  return meeting.status !== "recording";
}
