import { LevelMeter } from "@/components/level-meter";
import { Button } from "@/components/ui/button";
import { ErrorNote, Note } from "@/components/ui/note";
import { SwitchField } from "@/components/ui/switch-field";
import { useAction } from "@/hooks/use-action";
import { isComputerLevel } from "@/lib/sources";
import { type SteadyStatus, useRecording } from "@/stores/recording";
import { OpenSystemSettings, PermissionNote } from "./permission-note";
import { useCallSound } from "./use-call-sound";
import { type RecordingChanges, useRecordingChanges } from "./use-recording-changes";

interface CallSoundSwitchProps {
  status: SteadyStatus;
  changes: RecordingChanges;
}

/** Adds the other people on a call to the running recording, or leaves them out. */
export function CallSoundSwitch({ status, changes }: CallSoundSwitchProps) {
  const { on, missing, permission, turnOn, turnOff } = useCallSound(status, changes);
  const { busy, run } = useAction();
  // Its loudness, which this alone shows as often as it is measured.
  const level = useRecording((s) => s.status?.levels.find(isComputerLevel));
  return (
    <div className="space-y-2">
      <SwitchField
        label="Other people on the call"
        hint="Records what your Mac plays, such as Google Meet, Zoom or Discord."
        checked={on}
        disabled={busy}
        onChange={(checked) => void run(checked ? turnOn : turnOff)}
      />
      {level && <LevelMeter label="Call and computer sound" level={level} className="w-32" />}
      {missing && permission && permission !== "granted" && (
        <PermissionNote access="computer" permission={permission} onRequest={() => void run(turnOn)} />
      )}
    </div>
  );
}

/** Shown while the other people should be recorded but are not. */
export function CallSoundNote({ status }: { status: SteadyStatus }) {
  const changes = useRecordingChanges();
  const { permission, turnOn } = useCallSound(status, changes);
  const { busy, run } = useAction();
  return (
    <>
      <Note
        role="status"
        action={
          permission === "denied" ? (
            <OpenSystemSettings access="computer" />
          ) : (
            permission && (
              <Button size="sm" disabled={busy} onClick={() => void run(turnOn)}>
                Record Them
              </Button>
            )
          )
        }
      >
        The other people on your call aren't being recorded.
      </Note>
      {changes.error && <ErrorNote error={changes.error} />}
    </>
  );
}
