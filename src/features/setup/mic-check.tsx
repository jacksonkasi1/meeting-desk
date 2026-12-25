import { useState } from "react";
import { LevelMeter } from "@/components/level-meter";
import { Button } from "@/components/ui/button";
import { Row } from "@/components/ui/rows";
import { useMicTest } from "@/features/recording/use-mic-test";
import { levelFraction } from "@/lib/level-history";
import { microphonesOf, newSource } from "@/lib/sources";
import { api } from "@/services/api";
import { useSettings } from "@/stores/settings";
import { attempt } from "@/stores/toasts";
import type { TrackLevel, TrackSource } from "@/types";

/** Clearly a voice, not the hum of a room. */
const HEARD = 0.3;
const hears = (level?: TrackLevel) => !!level?.connected && !level.silent && levelFraction(level.rmsDb) >= HEARD;

/** The microphones used last, or the one the Mac uses itself. */
async function microphones(saved: TrackSource[]): Promise<TrackSource[]> {
  const devices = await api.listInputDevices();
  const known = microphonesOf(saved).filter((source) => devices.some((device) => device.id === source.deviceId));
  if (known.length > 0) return known;
  const usual = devices.find((device) => device.isDefault) ?? devices[0];
  return usual ? [newSource(usual.id)] : [];
}

/**
 * Listens for a moment, only when asked, to show that the microphone hears
 * something. Nothing is kept, and it lets go as soon as it has heard a voice.
 */
export function MicCheck() {
  const saved = useSettings((s) => s.settings?.sources);
  const [sources, setSources] = useState<TrackSource[] | null>(null);
  const [heard, setHeard] = useState(false);
  const { levels, silent, error } = useMicTest(sources ?? [], sources !== null);
  const level = levels.find(hears) ?? levels[0];
  const hearsNow = levels.some(hears);
  // A voice is enough: it lets go of the microphone at once.
  if (hearsNow && sources !== null) {
    setHeard(true);
    setSources(null);
  }

  const start = async () => {
    setHeard(false);
    const found = await attempt(() => microphones(saved ?? []));
    if (found) setSources(found);
  };
  const listening = sources !== null;
  const text = error
    ? error.message
    : heard
      ? "It hears you."
      : !listening
        ? "Listens for a moment to show that it hears you. Nothing is kept."
        : sources.length === 0
          ? "No microphone was found. Connect one, then test again."
          : silent.some(Boolean)
            ? "No sound yet. Say something, or choose another microphone in Settings, under Recording."
            : "Say something.";
  return (
    <Row
      title="Check the microphone"
      description={<span role="status">{text}</span>}
      below={listening && sources.length > 0 && <LevelMeter label="Microphone" level={level} className="animate-fade-in" />}
    >
      <Button onClick={() => (listening ? setSources(null) : void start())}>{listening ? "Stop" : heard ? "Test Again" : "Test"}</Button>
    </Row>
  );
}
