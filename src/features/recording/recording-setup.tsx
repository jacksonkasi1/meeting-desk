import { ChevronDown, Mic } from "lucide-react";
import { useId } from "react";
import { LanguagePicker } from "@/components/language-picker";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { Field } from "@/components/ui/field";
import { ErrorNote } from "@/components/ui/note";
import { Popover } from "@/components/ui/popover";
import { languageName } from "@/lib/languages";
import { microphoneSummary, sourceLevels, toggleSource } from "@/lib/sources";
import { type SteadyStatus, useRecording } from "@/stores/recording";
import { AdvancedAudio } from "./advanced-audio";
import { CallSoundSwitch } from "./call-sound";
import { MicrophoneList } from "./microphone-list";
import { useDevices } from "./use-devices";
import { useRecordingChanges } from "./use-recording-changes";

export const SETUP_LABEL = "Microphone and language";

interface RecordingSetupProps {
  status: SteadyStatus;
  open: boolean;
  onOpenChange: (open: boolean) => void;
}

/** What is being recorded, and the way to change it without stopping. */
export function RecordingSetup({ status, open, onOpenChange }: RecordingSetupProps) {
  const microphone = microphoneSummary(status);
  const language = status.language ? languageName(status.language) : "Auto-detect";
  return (
    <Popover
      label={SETUP_LABEL}
      align="end"
      open={open}
      onOpenChange={onOpenChange}
      className="max-h-(--radix-popover-content-available-height) w-104 overflow-y-auto p-5"
      trigger={
        <Button
          variant="ghost"
          size="sm"
          disabled={status.phase === "stopping"}
          aria-label={`${SETUP_LABEL}: ${microphone}, ${language}`}
          className="-mr-3"
        >
          <Mic />
          <span className="max-w-56 truncate">{microphone}</span>
          <span aria-hidden>·</span>
          {language}
          <ChevronDown />
        </Button>
      }
    >
      <Setup status={status} />
    </Popover>
  );
}

export function Setup({ status }: { status: SteadyStatus }) {
  const id = useId();
  // Only while this is open, so its meters move.
  const levels = useRecording((s) => s.status?.levels) ?? [];
  const { devices, error: deviceError } = useDevices();
  const changes = useRecordingChanges();
  const { error, setLanguage, editMicrophones } = changes;
  const connected = status.sources.filter((s) => devices?.some((d) => d.id === s.deviceId));
  const problem = error ?? deviceError;
  return (
    <div className="space-y-5">
      <section aria-labelledby={`${id}-microphone`}>
        <h2 id={`${id}-microphone`} className="mb-1.5 text-label font-medium">
          Microphone
        </h2>
        {devices ? (
          <MicrophoneList
            devices={devices}
            sources={connected}
            test={{ levels: sourceLevels(connected, devices, levels), silent: [] }}
            onToggle={(deviceId) =>
              void editMicrophones((microphones) => toggleSource(microphones, deviceId))
            }
          />
        ) : (
          <Card className="h-12" />
        )}
      </section>
      <CallSoundSwitch status={status} changes={changes} />
      <Field label="Language" htmlFor={`${id}-language`}>
        <LanguagePicker
          id={`${id}-language`}
          value={status.language}
          onChange={(language) => void setLanguage(language)}
          className="w-full"
        />
      </Field>
      {problem && <ErrorNote error={problem} />}
      {devices && (
        <AdvancedAudio
          devices={devices}
          sources={connected}
          onChange={(sources) => void editMicrophones(() => sources)}
        />
      )}
    </div>
  );
}
