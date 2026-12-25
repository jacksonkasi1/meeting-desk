import { Tooltip } from "@/components/ui/tooltip";
import { clock } from "@/lib/format";

interface PassageTimeProps {
  ms: number;
  /** With audio, the time is also the way to hear from there. */
  onSeek?: (() => void) | null;
  tabIndex?: number;
}

/** When something was said, counted from the start of the meeting. */
export function PassageTime({ ms, onSeek, tabIndex }: PassageTimeProps) {
  const time = <time className="shrink-0 text-caption text-muted tabular-nums">{clock(ms)}</time>;
  if (!onSeek) return time;
  return (
    <Tooltip content="Move the player here">
      <button
        type="button"
        aria-label={`Move the player to ${clock(ms)}`}
        tabIndex={tabIndex}
        onClick={onSeek}
        className="shrink-0 rounded-control outline-focus hover:[&_time]:text-ink focus-visible:outline-2"
      >
        {time}
      </button>
    </Tooltip>
  );
}
