import type { TrackLevel } from "@/types";

/** Meters show this range; quieter sound reads as an empty meter. */
const FLOOR_DB = -60;

export function levelFraction(db: number): number {
  return Math.min(1, Math.max(0, (db - FLOOR_DB) / -FLOOR_DB));
}

/**
 * The loudest track in each status update, newest last. Bounded: about three
 * minutes at ten updates a second, more than the widest waveform can show.
 */
export class LevelHistory {
  static readonly LIMIT = 1800;
  readonly values: number[] = [];

  add(levels: TrackLevel[]): void {
    const loudest = Math.max(-90, ...levels.filter((l) => l.connected).map((l) => l.rmsDb));
    this.values.push(levelFraction(loudest));
    if (this.values.length > LevelHistory.LIMIT) this.values.shift();
  }
}
