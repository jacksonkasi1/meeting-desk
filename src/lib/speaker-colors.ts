import type { CSSProperties } from "react";

/** As many as there are `--speaker-…` tokens. */
const COLORS = 10;

/** The colour of a speaker's name. The same before and after a recording ends. */
export const speakerInk = (slot: number): string => `var(--speaker-${Math.abs(slot) % COLORS})`;

/** The quiet background of what they said: the same colour, mostly washed out. */
export const speakerTint = (slot: number): CSSProperties => ({
  background: `color-mix(in srgb, ${speakerInk(slot)} var(--speaker-tint), var(--canvas))`,
});
