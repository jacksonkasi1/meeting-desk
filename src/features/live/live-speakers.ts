import type { CSSProperties } from "react";
import { speakerInk, speakerTint } from "@/lib/speaker-colors";
import type { LiveSpeaker } from "@/types";

export const GUESS_HINT = "A guess while recording. Speakers are checked after you stop.";

export interface SpeakerStyle {
  key: string;
  name: string;
  color: string;
  background: CSSProperties;
}

const inColor = (key: string, name: string, slot: number): SpeakerStyle => ({
  key,
  name,
  color: speakerInk(slot),
  background: speakerTint(slot),
});

export function describeLiveSpeaker(speaker: LiveSpeaker): SpeakerStyle {
  switch (speaker.kind) {
    case "you":
      return inColor("you", "You", 0);
    case "voice":
      return inColor(`voice:${speaker.number}`, `Speaker ${speaker.number}`, speaker.number);
    case "others":
      return { key: "others", name: "Others", color: "var(--muted)", background: { background: "var(--subtle)" } };
  }
}

export const liveSpeakerKey = (speaker: LiveSpeaker | null): string | null =>
  speaker ? describeLiveSpeaker(speaker).key : null;
