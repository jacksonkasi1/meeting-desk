import { useEffect } from "react";
import { SmallWindow } from "@/app/small-window";
import { NotRecording } from "@/features/recording/not-recording";
import { useCommandKeys } from "@/hooks/use-command-keys";
import { windows } from "@/services/windows";
import { followAssistant } from "@/stores/assistant";
import { followRecording } from "@/stores/follow-recording";
import { useNav } from "@/stores/nav";
import { useRecording } from "@/stores/recording";
import { attempt } from "@/stores/toasts";
import { Frame } from "./frame";
import { LIFE } from "./life";
import { NotetakerHeader } from "./notetaker-header";
import { Recorded } from "./recorded";
import { RecordingNow } from "./recording-now";

const KEYS = { w: () => void attempt(windows.close) };

/** The window for a meeting that is recorded beside other work. */
export function Notetaker() {
  useEffect(followRecording, []);
  useEffect(followAssistant, []);
  useCommandKeys(KEYS);
  return (
    <SmallWindow life={LIFE}>
      <Meeting />
    </SmallWindow>
  );
}

function Meeting() {
  const status = useRecording((s) => s.steady);
  const recorded = useNav((s) => (s.route.name === "transcript" ? s.route.id : null));
  if (status) return <RecordingNow status={status} />;
  if (recorded) return <Recorded meetingId={recorded} />;
  return (
    <Frame silent header={<NotetakerHeader title="Notetaker" path={null} />}>
      <NotRecording />
    </Frame>
  );
}
