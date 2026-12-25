/** The speeds in the order the button goes through them. */
export const SPEEDS = [1, 1.25, 1.5, 2, 0.75];

const KEY = "playback-speed";

export const nextSpeed = (speed: number): number => SPEEDS[(SPEEDS.indexOf(speed) + 1) % SPEEDS.length] ?? 1;

/** The speed a person chose last, on this Mac. */
export function rememberedSpeed(): number {
  const kept = Number(localStorage.getItem(KEY));
  return SPEEDS.includes(kept) ? kept : 1;
}

export const rememberSpeed = (speed: number) => localStorage.setItem(KEY, String(speed));

/** 1× or 1.5×. */
export const speedText = (speed: number) => `${speed}×`;
