import type { LiveTranscript, RecordingPhase } from "@/types";

/** The one line beside the state of the recording. */
export function explain(
  phase: RecordingPhase,
  live: LiveTranscript | null,
  speakersFollow: boolean,
): string {
  if (phase === "paused") return "Nothing is recorded until you resume.";
  if (phase === "stopping") return "";
  if (live?.state === "behind") return "This Mac is catching up. Your recording is not affected.";
  if (live?.state === "off") {
    return live.message ?? "The live transcript has stopped. Your recording is not affected.";
  }
  return speakersFollow ? live?.lines.some((line) => line.speaker) ? "Speakers are checked after you stop." : "Speakers are added after you stop." : "";
}

/** Shown in place of the words until there are some. */
export function waitingFor(phase: RecordingPhase, live: LiveTranscript | null): string {
  if (phase === "stopping") return "Saving…";
  if (phase === "paused") return "Words appear here when you resume.";
  if (!live || live.state === "starting") return "Getting ready…";
  return "Listening. Start speaking.";
}
