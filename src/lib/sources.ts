import type { SteadyStatus } from "@/stores/recording";
import type { InputDevice, TrackLevel, TrackSource } from "@/types";

export const newSource = (deviceId: string): TrackSource => ({
  deviceId,
  separateChannels: false,
  participant: null,
});

/** What the Mac plays: the other people on a call. Not a microphone, so never listed as one. */
const COMPUTER = { deviceId: "computer-sound", label: "Computer sound" };

export const computerSource = (): TrackSource => newSource(COMPUTER.deviceId);
export const isComputer = (source: TrackSource): boolean => source.deviceId === COMPUTER.deviceId;
export const isComputerLevel = (level: Pick<TrackLevel, "label">): boolean => level.label === COMPUTER.label;

export const microphonesOf = (sources: TrackSource[]): TrackSource[] =>
  sources.filter((s) => !isComputer(s));
export const microphoneLevels = <T extends Pick<TrackLevel, "label">>(levels: T[]): T[] =>
  levels.filter((l) => !isComputerLevel(l));

/** Other microphones, with the computer sound left as it is. */
export const withMicrophones = (sources: TrackSource[], microphones: TrackSource[]): TrackSource[] => [
  ...microphones,
  ...sources.filter(isComputer),
];

/** The same microphones, with or without the computer sound. */
export const withComputer = (sources: TrackSource[], on: boolean): TrackSource[] =>
  on ? [...microphonesOf(sources), computerSource()] : microphonesOf(sources);

/** The saved microphones that are connected, or the Mac's default one. */
export function connectedSources(saved: TrackSource[], devices: InputDevice[]): TrackSource[] {
  const connected = saved.filter((s) => devices.some((d) => d.id === s.deviceId));
  if (connected.length > 0) return connected;
  const fallback = devices.find((d) => d.isDefault) ?? devices[0];
  return fallback ? [newSource(fallback.id)] : [];
}

export function toggleSource(sources: TrackSource[], deviceId: string): TrackSource[] {
  return sources.some((s) => s.deviceId === deviceId)
    ? sources.filter((s) => s.deviceId !== deviceId)
    : [...sources, newSource(deviceId)];
}

/** The level of each microphone, found by name: tracks are labelled with it. */
export function sourceLevels(
  sources: TrackSource[],
  devices: InputDevice[],
  levels: TrackLevel[],
): (TrackLevel | undefined)[] {
  return sources.map(({ deviceId }) => {
    const name = devices.find((d) => d.id === deviceId)?.name;
    return levels.find(({ label }) => name && (label === name || label.startsWith(`${name} channel `)));
  });
}

/** "MacBook Pro Microphone", or how many there are. */
export function microphoneSummary({ sources, levels }: Pick<SteadyStatus, "sources" | "levels">): string {
  const { length } = microphonesOf(sources);
  if (length > 1) return `${length} microphones`;
  return microphoneLevels(levels)[0]?.label.replace(/ channel \d+$/, "") ?? "Microphone";
}
