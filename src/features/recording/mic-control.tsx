import { Mic } from "lucide-react";
import { IconButton } from "@/components/ui/icon-button";
import { Popover } from "@/components/ui/popover";
import { cn } from "@/lib/cn";
import { languageName } from "@/lib/languages";
import { levelFraction } from "@/lib/level-history";
import { isComputerLevel, microphoneLevels, microphoneSummary } from "@/lib/sources";
import { type SteadyStatus, useNoSound, useRecording } from "@/stores/recording";
import type { TrackLevel } from "@/types";
import { Setup, SETUP_LABEL } from "./recording-setup";

interface MicControlProps {
  status: SteadyStatus;
  open: boolean;
  onOpenChange: (open: boolean) => void;
}

const loudest = (levels: TrackLevel[]): number =>
  Math.max(-90, ...levels.filter((l) => l.connected).map((l) => l.rmsDb));

/** One compact icon button in the header with tiny measured level marks inside. */
export function MicControl({ status, open, onOpenChange }: MicControlProps) {
  const noSound = useNoSound();
  const micLevels = microphoneLevels(status.levels);
  const withComputer = status.levels.some(isComputerLevel);
  const hasProblem =
    noSound || micLevels.some((level) => !level.connected || level.clipping);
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
        <IconButton
            label={`${SETUP_LABEL}: ${microphone}, ${language}`}
            hint={`${microphone}${withComputer ? " and computer sound" : ""} · ${language}`}
            aria-description={withComputer ? "Call and computer sound is recorded too" : undefined}
            disabled={status.phase === "stopping"}
            className={cn(
              "w-auto gap-1 px-2",
              hasProblem && "bg-warn-soft text-warn-text hover:bg-warn-soft hover:text-warn-text",
            )}
          >
            <Mic aria-hidden />
            <TinyBars warning={hasProblem} paused={status.phase !== "recording"} />
        </IconButton>
      }
    >
      <Setup status={status} />
    </Popover>
  );
}

/** The loudness of the microphones and of the computer. Drawn as often as it is measured, and nothing else with it. */
function TinyBars({ warning, paused }: { warning: boolean; paused: boolean }) {
  const levels = useRecording((s) => s.status?.levels) ?? [];
  const computerLevel = levels.find(isComputerLevel);
  return (
    <span aria-hidden className="flex h-3.5 items-end gap-px">
      <TinyBar value={levelFraction(loudest(microphoneLevels(levels)))} warning={warning} paused={paused} />
      {computerLevel && (
        <TinyBar
          value={computerLevel.connected ? levelFraction(computerLevel.rmsDb) : 0}
          warning={false}
          paused={paused}
        />
      )}
    </span>
  );
}

function TinyBar({
  value,
  warning,
  paused,
}: {
  value: number;
  warning: boolean;
  paused: boolean;
}) {
  const height = paused ? 15 : Math.max(15, Math.round(value * 100));
  return (
    <span className="flex h-full w-0.5 items-end overflow-hidden rounded-full bg-press">
      <span
        className={cn(
          "w-full rounded-full transition-[height] duration-100",
          paused ? "bg-line-strong" : warning ? "bg-warn-text" : "bg-accent",
        )}
        style={{ height: `${height}%` }}
      />
    </span>
  );
}
