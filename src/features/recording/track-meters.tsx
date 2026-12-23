import { LevelMeter } from "@/components/level-meter";
import type { TrackLevel } from "@/types";

function problem(level: TrackLevel): string | null {
  if (!level.connected) return "Disconnected";
  if (level.clipping) return "Too loud";
  if (level.silent) return "No sound";
  return null;
}

/** One microphone that is only quiet has nothing to add to the waveform. */
const worthShowing = (level: TrackLevel) => !level.connected || level.clipping;

export function TrackMeters({ levels }: { levels: TrackLevel[] }) {
  if (levels.length < 2 && !levels.some(worthShowing)) return null;
  return (
    <ul aria-label="Microphones" className="mb-3 flex flex-wrap gap-x-6 gap-y-1 text-caption">
      {levels.map((level) => {
        const text = problem(level);
        return (
          <li key={level.index} className="flex h-5 min-w-0 items-center gap-2">
            <span className="truncate text-muted">{level.label}</span>
            <LevelMeter label={level.label} level={level} className="w-12 shrink-0" />
            {text && <span className="shrink-0 font-medium text-warn-text">{text}</span>}
          </li>
        );
      })}
    </ul>
  );
}
