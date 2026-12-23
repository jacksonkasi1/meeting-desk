import { Button } from "@/components/ui/button";
import { Note } from "@/components/ui/note";
import { microphoneSummary, microphonesOf } from "@/lib/sources";
import { useSpeechModelMissing } from "@/stores/models";
import { go } from "@/stores/nav";
import { useNoSound } from "@/stores/recording";
import { useMemoryOnly } from "@/stores/settings";
import type { RecordingStatus } from "@/types";
import { CallSoundNote } from "./call-sound";
import { useCallSoundMissing } from "./use-call-sound";

interface RecordingNotesProps {
  status: RecordingStatus;
  onChangeMicrophone: () => void;
}

/** What a person should know while recording. Usually nothing. */
export function RecordingNotes({ status, onChangeMicrophone }: RecordingNotesProps) {
  const noSound = useNoSound();
  const modelMissing = useSpeechModelMissing();
  const memoryOnly = useMemoryOnly();
  const callSoundMissing = useCallSoundMissing(status) && status.phase !== "stopping";
  const { warnings, sources } = status;
  if (!noSound && !callSoundMissing && !modelMissing && !memoryOnly && warnings.length === 0) return null;
  return (
    <div className="mt-4 space-y-2">
      {noSound && (
        <Note
          tone="warn"
          role="status"
          action={
            <Button size="sm" onClick={onChangeMicrophone}>
              Change Microphone
            </Button>
          }
        >
          {microphonesOf(sources).length > 1
            ? "No sound is coming from your microphones. Check that they aren't muted, or choose others."
            : `No sound is coming from ${microphoneSummary(status)}. Check that it isn't muted, or choose another.`}
        </Note>
      )}
      {callSoundMissing && <CallSoundNote status={status} />}
      {warnings.map((warning) => (
        <Note key={warning} tone="warn" role="status">
          {warning}
        </Note>
      ))}
      {modelMissing && (
        <Note
          action={
            <Button size="sm" onClick={() => go({ name: "models" })}>
              Open AI Models
            </Button>
          }
        >
          To turn this recording into text, add a speech model. You can do that later.
        </Note>
      )}
      {memoryOnly && <Note>Keep Meeting Desk open. If it quits, this recording is lost.</Note>}
    </div>
  );
}
