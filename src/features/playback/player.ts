import { create } from "zustand";
import { api, on, toAppError } from "@/services/api";
import { notifyError, notifyHint } from "@/stores/toasts";
import type { Meeting, Playback, Segment } from "@/types";
import { rememberedSpeed, rememberSpeed } from "./speeds";

interface PlayerState {
  /** The meeting on the screen, if its sound can be played. */
  meetingId: string | null;
  playing: boolean;
  /** Where it was at the moment `at`, which is on the clock of the page. */
  positionMs: number;
  at: number;
  durationMs: number;
  speed: number;
  /** The one passage that is played, while it is. */
  passageId: string | null;
  /** Nothing is marked before it was played or moved. */
  touched: boolean;
}

const START = { playing: false, positionMs: 0, at: 0, passageId: null, touched: false };

/** The sound of the meeting on the screen. Rust plays it; this follows. */
export const usePlayer = create<PlayerState>(() => ({
  ...START,
  meetingId: null,
  durationMs: 0,
  speed: rememberedSpeed(),
}));

const { getState: get, setState: set } = usePlayer;

/** Short of the end by less than this counts as the end. */
const AT_END_MS = 200;
let holesTold = false;
/** Requests to play that Rust has not answered yet. */
let asked = 0;
let newest = 0;

/** Asks Rust to play, and takes its answer as the newest there is. */
function ask(request: Promise<Playback>, still: () => boolean) {
  asked++;
  const mine = ++newest;
  request
    .finally(() => asked--)
    .then((playback) => mine === newest && follow(playback), (cause: unknown) => {
      if (still()) set({ playing: false, positionMs: positionNow(), passageId: null });
      notifyError(toAppError(cause));
    });
}

/**
 * Where it is now. Between two messages from Rust the page counts on by
 * itself, at the speed that is set.
 */
export function positionNow(state: PlayerState = get(), now = performance.now()): number {
  if (!state.playing) return state.positionMs;
  return Math.min(state.durationMs, state.positionMs + (now - state.at) * state.speed);
}

function follow(playback: Playback | null) {
  const { meetingId } = get();
  if (!playback) {
    if (get().playing) set({ playing: false, positionMs: positionNow(), passageId: null });
    return;
  }
  if (playback.meetingId !== meetingId) return;
  if (playback.holes && !holesTold) {
    holesTold = true;
    notifyHint("Part of the audio can't be read. It plays as silence.");
  }
  set({
    playing: playback.playing,
    positionMs: playback.positionMs,
    at: performance.now(),
    durationMs: playback.durationMs || get().durationMs,
    speed: playback.speed,
    passageId: playback.playing ? playback.passageId : null,
  });
}

/** For as long as a meeting with sound is on the screen. Returns how to leave it. */
export function openPlayer(meeting: Meeting): () => void {
  holesTold = false;
  set({ ...START, meetingId: meeting.id, durationMs: meeting.durationMs, speed: rememberedSpeed() });
  // Something may already be playing, after the page was loaded again.
  void api.playbackState().then(
    (playback) => playback?.meetingId === get().meetingId && (set({ touched: true }), follow(playback)),
    () => undefined,
  );
  // A message from before a jump that is still on its way would move it back.
  const stop = on("playback", (playback) => asked === 0 && follow(playback));
  return () => {
    stop();
    if (get().meetingId !== meeting.id) return;
    set({ ...START, meetingId: null });
    void api.stopPlayback().catch(() => undefined);
  };
}

function playFrom(ms: number) {
  const { meetingId, speed } = get();
  if (!meetingId) return;
  set({ playing: true, positionMs: ms, at: performance.now(), passageId: null, touched: true });
  ask(api.playMeeting(meetingId, ms, speed), () => get().passageId === null);
}

export function pause() {
  if (!get().playing) return;
  set({ playing: false, positionMs: positionNow(), passageId: null });
  void api.pausePlayback().catch(() => undefined);
}

export function togglePlaying() {
  const state = get();
  if (state.playing) return pause();
  const from = positionNow(state);
  playFrom(from >= state.durationMs - AT_END_MS ? 0 : from);
}

/** Moves to a place. It goes on playing if it was. */
export function seek(ms: number) {
  const state = get();
  const to = Math.max(0, Math.min(state.durationMs, ms));
  if (state.playing) playFrom(to);
  else set({ positionMs: to, at: performance.now(), touched: true });
}

export function setSpeed(speed: number) {
  rememberSpeed(speed);
  set({ positionMs: positionNow(), at: performance.now(), speed });
  if (get().playing) void api.setPlaybackSpeed(speed).catch(() => undefined);
}

/** Plays one passage as its own microphone heard it, or stops it. */
export function togglePassage(segment: Segment) {
  const state = get();
  if (state.playing && state.passageId === segment.id) return pause();
  set({ playing: true, positionMs: segment.startMs, at: performance.now(), passageId: segment.id, touched: true });
  ask(api.playSegment(segment.id, state.speed), () => get().passageId === segment.id);
}
