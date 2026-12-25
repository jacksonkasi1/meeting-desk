import { useLiveTranscript } from "@/hooks/use-live-transcript";
import { useSpeakerModelMissing, useSpeechModelMissing } from "@/stores/models";
import { useSettings } from "@/stores/settings";
import type { LiveLine, RecordingStatus } from "@/types";
import { explain, waitingFor } from "./explain";

const NO_LINES: LiveLine[] = [];

export interface LiveWords {
  /** Whether there are words, or will be. */
  words: boolean;
  lines: LiveLine[];
  /** In place of the words until there are some. */
  waiting: string;
  /** In place of the words when there will be none. */
  message: string;
  /** The one line beside the state of the recording. */
  explanation: string;
  /** Words are written at this moment. */
  arriving: boolean;
}

/** The words of a recording that runs, and what to say about them. */
export function useLiveWords({ meetingId, phase }: Pick<RecordingStatus, "meetingId" | "phase">): LiveWords {
  const live = useLiveTranscript(meetingId);
  const expected = useSettings((s) => !!s.settings?.liveTranscript && !!s.info?.liveTranscriptSupported);
  const modelMissing = useSpeechModelMissing();
  const speakersFollow = !useSpeakerModelMissing();
  // Until the backend answers, the settings say whether words are coming.
  const words = live
    ? live.state !== "off" || live.lines.length > 0
    : live === undefined && expected && !modelMissing;
  return {
    words,
    lines: live?.lines ?? NO_LINES,
    waiting: waitingFor(phase, live ?? null),
    message: modelMissing ? "" : (live?.message ?? "The transcript is written after you stop."),
    explanation:
      words || phase === "paused" || phase === "stopping" ? explain(phase, live ?? null, speakersFollow) : "",
    arriving: phase === "recording" && words && live?.state === "on",
  };
}
