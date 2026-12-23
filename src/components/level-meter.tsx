import { cn } from "@/lib/cn";
import { levelFraction } from "@/lib/level-history";
import type { TrackLevel } from "@/types";

interface LevelMeterProps {
  label: string;
  level?: TrackLevel;
  className?: string;
}

/** The measured level of one track. Empty means no sound, never an estimate. */
export function LevelMeter({ label, level, className }: LevelMeterProps) {
  const value = level?.connected ? levelFraction(level.rmsDb) : 0;
  return (
    <div
      role="meter"
      aria-label={`${label} level`}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={Math.round(value * 100)}
      className={cn("h-1.5 overflow-hidden rounded-full bg-press", className)}
    >
      <div
        className={cn("h-full rounded-full transition-[width] duration-100", level?.clipping ? "bg-warn-text" : "bg-accent")}
        style={{ width: `${value * 100}%` }}
      />
    </div>
  );
}
