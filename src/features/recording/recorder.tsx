import { Pause, Play, SlidersHorizontal, Square } from "lucide-react";
import { Popover } from "@/components/ui/popover";
import { Tooltip } from "@/components/ui/tooltip";
import { cn } from "@/lib/cn";
import { PHASE_LABEL } from "@/lib/labels";
import { languageName } from "@/lib/languages";
import { isComputerLevel, microphoneLevels, microphoneSummary } from "@/lib/sources";
import { useNav } from "@/stores/nav";
import { useRecordOffer } from "@/stores/record-offer";
import { type SteadyStatus, useNoSound, useRecording } from "@/stores/recording";
import { RecordButton } from "./record-button";
import { RecorderMics } from "./recorder-mics";
import { RecorderMute } from "./recorder-mute";
import { showRecorderSetup, useRecorderSetup } from "./recorder-setup";
import { PART } from "./recorder-styles";
import { RecorderTime } from "./recorder-time";
import { Setup, SETUP_LABEL } from "./recording-setup";
import { useRecorder } from "./use-recorder";

/**
 * At the same place in the top bar of every page: Record, and the running
 * recording once there is one. A screen with a large button of its own for it has none here.
 */
export function Recorder() {
  const status = useRecording((s) => s.steady);
  const own = useRecordOffer((s) => s.own > 0);
  if (status) return <RecorderControl status={status} />;
  return own ? null : <RecordButton />;
}

/**
 * One control for a recording: its sound and time, which lead to it, what is
 * recorded, the microphone on or muted, pause or go on, stop, and the list of
 * microphones.
 */
function RecorderControl({ status }: { status: SteadyStatus }) {
  const { paused, stopping, locked, togglePause, stop } = useRecorder(status);
  const here = useNav((s) => s.route.name === "recording");
  const go = useNav((s) => s.go);
  return (
    <div
      role="group"
      aria-label={PHASE_LABEL[status.phase]}
      className={cn(
        "ml-2 flex h-7 shrink-0 animate-pop-in items-stretch divide-x divide-white/25 rounded-control bg-accent-solid text-white shadow-button transition-opacity",
        stopping && "opacity-75",
      )}
    >
      <Tooltip content={here ? status.title : "Go to Recording"}>
        <button
          type="button"
          aria-label={`${PHASE_LABEL[status.phase]}: ${status.title}`}
          aria-current={here ? "page" : undefined}
          onClick={() => go({ name: "recording" })}
          className={PART}
        >
          <RecorderTime paused={status.phase !== "recording"} />
        </button>
      </Tooltip>
      <Recorded status={status} />
      <RecorderMute status={status} />
      <Tooltip content={paused ? "Resume" : "Pause"} shortcut="⌥⌘P">
        <button type="button" aria-label={paused ? "Resume" : "Pause"} disabled={locked} onClick={togglePause} className={PART}>
          {paused ? <Play aria-hidden fill="currentColor" /> : <Pause aria-hidden fill="currentColor" />}
        </button>
      </Tooltip>
      <Tooltip content={stopping ? "Saving…" : "Stop Recording"}>
        <button type="button" aria-label={stopping ? "Saving…" : "Stop Recording"} disabled={locked} onClick={stop} className={PART}>
          <Square aria-hidden fill="currentColor" className="size-3!" />
        </button>
      </Tooltip>
      <RecorderMics status={status} disabled={stopping} />
    </div>
  );
}

/** Opens what is recorded and in which language. It turns to a warning when a microphone gives no sound. */
function Recorded({ status }: { status: SteadyStatus }) {
  const open = useRecorderSetup((s) => s.open);
  const noSound = useNoSound();
  const problem = noSound || microphoneLevels(status.levels).some((level) => !level.connected || level.clipping);
  const withComputer = status.levels.some(isComputerLevel);
  const microphone = microphoneSummary(status);
  const language = status.language ? languageName(status.language) : "Auto-detect";
  return (
    <Popover
      label={SETUP_LABEL}
      align="end"
      open={open}
      onOpenChange={showRecorderSetup}
      className="max-h-(--radix-popover-content-available-height) w-104 max-w-dialog-fit overflow-y-auto p-5 text-ink"
      trigger={
        <button
          type="button"
          aria-label={`${SETUP_LABEL}: ${microphone}, ${language}`}
          aria-description={withComputer ? "Call and computer sound is recorded too" : undefined}
          title={`${microphone}${withComputer ? " and computer sound" : ""} · ${language}`}
          disabled={status.phase === "stopping"}
          className={cn(PART, problem && "bg-warn-soft text-warn-text hover:bg-warn-soft")}
        >
          <SlidersHorizontal aria-hidden className={cn(status.phase !== "recording" && "opacity-55")} />
        </button>
      }
    >
      <Setup status={status} />
    </Popover>
  );
}
