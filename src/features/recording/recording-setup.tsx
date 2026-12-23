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
import type { RecordingStatus } from "@/types";
import { AdvancedAudio } from "./advanced-audio";
import { MicrophoneList } from "./microphone-list";
import { useDevices } from "./use-devices";
import { useRecordingChanges } from "./use-recording-changes";

const LABEL = "Microphone and language";

interface RecordingSetupProps {
  status: RecordingStatus;
  open: boolean;
  onOpenChange: (open: boolean) => void;
}

/** What is being recorded, and the way to change it without stopping. */
export function RecordingSetup({ status, open, onOpenChange }: RecordingSetupProps) {
  const microphone = microphoneSummary(status);
  const language = status.language ? languageName(status.language) : "Auto-detect";
  return (
    <Popover
      label={LABEL}
      align="end"
      open={open}
      onOpenChange={onOpenChange}
      className="max-h-(--radix-popover-content-available-height) w-104 overflow-y-auto p-5"
      trigger={
        <Button
          variant="ghost"
          size="sm"
          disabled={status.phase === "stopping"}
          aria-label={`${LABEL}: ${microphone}, ${language}`}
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

function Setup({ status }: { status: RecordingStatus }) {
  const id = useId();
  const { devices, error: deviceError } = useDevices();
  const { error, setLanguage, editSources } = useRecordingChanges();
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
            test={{ levels: sourceLevels(connected, devices, status.levels), silent: [] }}
            onToggle={(deviceId) =>
              editSources((sources) =>
                toggleSource(
                  // One that was unplugged cannot be opened again.
                  sources.filter((s) => devices.some((d) => d.id === s.deviceId)),
                  deviceId,
                ),
              )
            }
          />
        ) : (
          <Card className="h-12" />
        )}
      </section>
      <Field label="Language" htmlFor={`${id}-language`}>
        <LanguagePicker
          id={`${id}-language`}
          value={status.language}
          onChange={setLanguage}
          className="w-full"
        />
      </Field>
      {problem && <ErrorNote error={problem} />}
      {devices && (
        <AdvancedAudio
          devices={devices}
          sources={connected}
          onChange={(sources) => editSources(() => sources)}
        />
      )}
    </div>
  );
}
