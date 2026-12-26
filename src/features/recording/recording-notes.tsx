import { Button } from "@/components/ui/button";
import { Note } from "@/components/ui/note";
import { isComputerLevel, microphoneSummary, microphonesOf } from "@/lib/sources";
import { useSpeechModelMissing } from "@/stores/models";
import { go } from "@/stores/nav";
import { type SteadyStatus, useNoSound } from "@/stores/recording";
import { useMemoryOnly } from "@/stores/settings";
import { CallSoundNote } from "./call-sound";
import { useCallSoundMissing } from "./use-call-sound";
import { useMute } from "./use-mute";

const withCall = ({ levels }: SteadyStatus) => levels.some(isComputerLevel);

interface RecordingNotesProps {
  status: SteadyStatus;
  onChangeMicrophone: () => void;
}

/** What a person should know while recording. Usually nothing. */
export function RecordingNotes({ status, onChangeMicrophone }: RecordingNotesProps) {
  const noSound = useNoSound();
  const modelMissing = useSpeechModelMissing();
  const memoryOnly = useMemoryOnly();
  const callSoundMissing = useCallSoundMissing(status) && status.phase !== "stopping";
  const { warnings, sources } = status;
  const { muted, toggleMute } = useMute(status);
  if (!muted && !noSound && !callSoundMissing && !modelMissing && !memoryOnly && warnings.length === 0) return null;
  return (
    <div className="mt-4 space-y-2">
      {muted && (
        <Note
          role="status"
          action={
            <Button size="sm" onClick={toggleMute}>
              Unmute
            </Button>
          }
        >
          {withCall(status)
            ? "Your microphone is muted. The other people on the call are still recorded."
            : "Your microphone is muted. Nothing you say is recorded until you unmute."}
        </Note>
      )}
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
