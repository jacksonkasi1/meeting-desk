import type { Playback } from "@/types";
import type { Commands } from "./backend";
import { bus } from "./bus";
import { fail, found } from "./fail";
import { type State, transcriptOf } from "./state";

/** As Rust plays it: a place that moves with the clock, told four times a second. */
interface Deck {
  meetingId: string;
  passageId: string | null;
  playing: boolean;
  positionMs: number;
  at: number;
  durationMs: number;
  untilMs: number;
  speed: number;
  ended: boolean;
}

const MARGIN_MS = 150;
let deck: Deck | null = null;
let timer: ReturnType<typeof setInterval> | undefined;

const placeOf = (d: Deck) =>
  d.playing ? Math.min(d.untilMs, d.positionMs + (performance.now() - d.at) * d.speed) : d.positionMs;

function told(d: Deck): Playback {
  const { meetingId, passageId, playing, durationMs, speed, ended } = d;
  return { meetingId, passageId, playing, positionMs: Math.round(placeOf(d)), durationMs, speed, ended, holes: false };
}

function settle(d: Deck, change: Partial<Deck>) {
  Object.assign(d, { positionMs: placeOf(d), at: performance.now() }, change);
}

function tick() {
  if (!deck?.playing) return clearInterval(timer);
  if (placeOf(deck) >= deck.untilMs) settle(deck, { playing: false, ended: true });
  bus.emit("playback", told(deck));
}

function start(next: Deck): Playback {
  deck = next;
  clearInterval(timer);
  timer = setInterval(tick, 250);
  return told(next);
}

export function haltPlayback(): void {
  clearInterval(timer);
  deck = null;
}

function audible(state: State, meetingId: string) {
  const { meeting } = found(transcriptOf(state, meetingId));
  if (meeting.audioState !== "available") fail("audio_disposed", "The audio for this meeting is no longer available.");
  if (state.recording) fail("invalid_state", "Playback is off while recording, so it is not picked up by the microphone.");
  return meeting;
}

export const playbackCommands: Commands = {
  play_meeting: (state, { meetingId, fromMs, speed }) => {
    const { durationMs } = audible(state, meetingId);
    const from = fromMs >= durationMs ? 0 : fromMs;
    return start({
      meetingId,
      passageId: null,
      playing: true,
      positionMs: from,
      at: performance.now(),
      durationMs,
      untilMs: durationMs,
      speed,
      ended: false,
    });
  },
  play_segment: (state, { id, speed }) => {
    const all = [...state.transcripts.values()];
    const transcript = found(all.find((t) => t.segments.some((s) => s.id === id)));
    const segment = found(transcript.segments.find((s) => s.id === id));
    const { durationMs } = audible(state, transcript.meeting.id);
    return start({
      meetingId: transcript.meeting.id,
      passageId: id,
      playing: true,
      positionMs: Math.max(0, segment.startMs - MARGIN_MS),
      at: performance.now(),
      durationMs,
      untilMs: Math.min(durationMs, segment.endMs + MARGIN_MS),
      speed: speed ?? 1,
      ended: false,
    });
  },
  pause_playback: () => {
    if (!deck?.playing) return null;
    settle(deck, { playing: false });
    bus.emit("playback", told(deck));
    return null;
  },
  set_playback_speed: (_, { speed }) => {
    if (!deck) return null;
    settle(deck, { speed });
    bus.emit("playback", told(deck));
    return null;
  },
  playback_state: () => (deck ? told(deck) : null),
  stop_playback: () => {
    if (deck) bus.emit("playback", null);
    haltPlayback();
    return null;
  },
  delete_meeting_audio: (state, { meetingId }) => {
    const { meeting } = found(transcriptOf(state, meetingId));
    if (deck?.meetingId === meetingId) {
      haltPlayback();
      bus.emit("playback", null);
    }
    meeting.audioState = "disposed";
    const listed = state.meetings.find((m) => m.id === meetingId);
    if (listed) listed.audioState = "disposed";
    bus.emit("meetings-changed");
    return null;
  },
};
