import type { InputDevice, RecordingStatus, TrackLevel, TrackSource } from "@/types";

export const newSource = (deviceId: string): TrackSource => ({
  deviceId,
  separateChannels: false,
  participant: null,
});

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
export function microphoneSummary({ sources, levels }: RecordingStatus): string {
  if (sources.length > 1) return `${sources.length} microphones`;
  return levels[0]?.label.replace(/ channel \d+$/, "") ?? "Microphone";
}
