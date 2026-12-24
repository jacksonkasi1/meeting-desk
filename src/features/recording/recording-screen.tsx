import { COLUMN } from "@/components/page";
import { cn } from "@/lib/cn";
import { LiveFeed } from "@/features/live/live-feed";
import { useLiveTranscript } from "@/hooks/use-live-transcript";
import { useSpeakerModelMissing, useSpeechModelMissing } from "@/stores/models";
import { useRecording } from "@/stores/recording";
import { useSettings } from "@/stores/settings";
import type { LiveLine, RecordingStatus } from "@/types";
import { explain, waitingFor } from "./explain";
import { NotRecording } from "./not-recording";
import { RecordingBar } from "./recording-bar";
import { RecordingHeader } from "./recording-header";
import { RecordingPad } from "./recording-pad";
import { SoundView } from "./sound-view";

const NO_LINES: LiveLine[] = [];

export function RecordingScreen() {
  const status = useRecording((s) => s.status);
  return status ? <ActiveRecording status={status} /> : <NotRecording />;
}

function ActiveRecording({ status }: { status: RecordingStatus }) {
  const live = useLiveTranscript(status.meetingId);
  const expected = useSettings(
    (s) => !!s.settings?.liveTranscript && !!s.info?.liveTranscriptSupported,
  );
  const modelMissing = useSpeechModelMissing();
  const speakersFollow = !useSpeakerModelMissing();
  // Until the backend answers, the settings say whether words are coming.
  const words = live
    ? live.state !== "off" || live.lines.length > 0
    : live === undefined && expected && !modelMissing;
  const { phase } = status;
  return (
    <div className="flex h-full flex-col">
      <div className="gutter shrink-0 overflow-hidden">
        <div className={COLUMN}>
          <RecordingHeader
            status={status}
            explanation={words || phase === "paused" ? explain(phase, live ?? null, speakersFollow) : ""}
          />
        </div>
      </div>
      <div className="gutter min-h-0 flex-1 overflow-hidden">
        <div className={cn(COLUMN, "flex h-full gap-8")}>
          <div className="flex min-w-0 flex-1 flex-col">
            {words ? (
              <LiveFeed lines={live?.lines ?? NO_LINES} waiting={waitingFor(phase, live ?? null)} />
            ) : (
              <SoundView message={modelMissing ? "" : (live?.message ?? "The transcript is written after you stop.")} />
            )}
          </div>
          <RecordingPad meetingId={status.meetingId} />
        </div>
      </div>
      <RecordingBar status={status} sound={words} />
    </div>
  );
}
