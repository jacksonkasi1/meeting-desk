import { Mic, MicOff } from "lucide-react";
import { Tooltip } from "@/components/ui/tooltip";
import { cn } from "@/lib/cn";
import type { SteadyStatus } from "@/stores/recording";
import { PART } from "./recorder-styles";
import { muteLabel, useMute } from "./use-mute";

/** The microphone in the control of the top bar: on, or muted, which shows at a glance. */
export function RecorderMute({ status }: { status: SteadyStatus }) {
  const { muted, toggleMute } = useMute(status);
  const label = muteLabel(muted);
  return (
    <Tooltip content={label}>
      <button
        type="button"
        aria-label={label}
        aria-pressed={muted}
        disabled={status.phase === "stopping"}
        onClick={toggleMute}
        className={cn(PART, muted && "bg-warn-soft text-warn-text hover:bg-warn-soft")}
      >
        {muted ? <MicOff aria-hidden /> : <Mic aria-hidden />}
      </button>
    </Tooltip>
  );
}
