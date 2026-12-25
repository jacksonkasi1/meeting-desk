import { OnlineVoice } from "@/components/online-voice";
import { COLUMN } from "@/components/page";
import { RecordingControls } from "@/features/recording/recording-controls";
import { RecordingNotes } from "@/features/recording/recording-notes";
import { RecordingSummary } from "@/features/recording/recording-summary";
import { useLiveWords } from "@/features/recording/use-live-words";
import { WordsPanel } from "@/features/recording/words-panel";
import { go, useNav } from "@/stores/nav";
import type { SteadyStatus } from "@/stores/recording";
import { Frame } from "./frame";
import { MeetingTabs } from "./meeting-tabs";
import { NotetakerHeader } from "./notetaker-header";

/** While a recording runs. */
export function RecordingNow({ status }: { status: SteadyStatus }) {
  const live = useLiveWords(status);
  const target = useNav((s) => (s.route.name === "recording" ? s.route : null));
  const { meetingId, title } = status;
  return (
    <Frame
      header={
        <NotetakerHeader title={title} path="recording">
          <RecordingControls status={status} />
          <OnlineVoice />
        </NotetakerHeader>
      }
    >
      <div className="shrink-0 px-3 *:mt-3">
        {/* Its settings need more room than there is here. */}
        <RecordingNotes status={status} onChangeMicrophone={() => go({ name: "settings", tab: "recording" })} />
      </div>
      <MeetingTabs
        key={meetingId}
        meetingId={meetingId}
        title={title}
        wordsArriving={live.arriving}
        transcript={
          <>
            {live.explanation && (
              <p role="status" className="gutter shrink-0 overflow-hidden text-caption text-muted"><span className={`${COLUMN} block pt-3 pb-2`}>{live.explanation}</span></p>
            )}
            <WordsPanel live={live} target={target} />
          </>
        }
        summary={<RecordingSummary />}
      />
    </Frame>
  );
}
