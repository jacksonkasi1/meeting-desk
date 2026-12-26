import { isComputer, isComputerLevel, microphonesOf } from "@/lib/sources";
import type { LiveTranscript, TrackLevel, TrackSource } from "@/types";
import type { Commands } from "./backend";
import { bus } from "./bus";
import { enqueue } from "./commands-meetings";
import { fail, found } from "./fail";
import { hear, update } from "./live";
import { makeLevels, makeRecording, type State } from "./state";

const TICK_MS = 100;

/** Kept from an earlier recording until its transcript is written. */
function savedWords(state: State, meetingId: string): LiveTranscript | null {
  const lines = state.savedWords.get(meetingId);
  return lines?.length ? { meetingId, state: "off", message: null, lines: structuredClone(lines) } : null;
}

/** Speech-shaped sound: phrases with short pauses, different on each track. */
function voice(level: TrackLevel, now: number, muted = false): TrackLevel {
  if (muted && !isComputerLevel(level)) return { ...level, rmsDb: -90, peakDb: -90 };
  if (!level.connected || level.silent) return { ...level, rmsDb: -90, peakDb: -90 };
  const t = now / 1000 + level.index * 3.7;
  const phrase = Math.max(0, Math.sin(t * 0.9) + 0.55);
  const syllable = 0.55 + 0.45 * Math.sin(t * 11) * Math.sin(t * 4.3);
  const rmsDb = -58 + 44 * Math.min(1, phrase) * syllable + Math.random() * 5;
  return { ...level, rmsDb, peakDb: rmsDb + 6 };
}

function tick(state: State, now = Date.now()): void {
  const live = state.recording;
  if (!live) return;
  if (live.phase === "recording") {
    live.elapsedMs += TICK_MS;
    live.levels = live.levels.map((level) => voice(level, now, live.muted));
    if (state.live) hear(state.live, live.elapsedMs);
  }
  bus.emit("recording-status", live);
}

/** Without permission the recording runs with the microphones alone. */
const opened = (state: State, sources: TrackSource[]): TrackSource[] =>
  state.computerPermission === "granted" ? sources : microphonesOf(sources);

let timer: ReturnType<typeof setInterval> | undefined;

/** Stops the status events of a state that is being replaced. */
export const halt = (): void => clearInterval(timer);

/** Starts sending status events; also used when the app opens mid-recording. */
export function run(state: State): void {
  clearInterval(timer);
  timer = setInterval(() => (state.recording ? tick(state) : clearInterval(timer)), TICK_MS);
}

export const recordingCommands: Commands = {
  call_notice: () => null,
  answer_call_notice: () => {
    bus.emit("call-notice", null);
    return null;
  },
  list_input_devices: (state) => state.devices,
  mic_permission: (state) => state.permission,
  request_mic_permission: (state) => (state.permission = "granted"),
  open_mic_settings: () => null,
  computer_sound_permission: (state) => state.computerPermission,
  request_computer_sound_permission: (state) => (state.computerPermission = "granted"),
  open_computer_sound_settings: () => null,
  start_mic_test: (state, { sources }) => {
    if (state.recording) fail("invalid_state", "A recording is already using the microphone.");
    state.testing = sources;
    return null;
  },
  mic_test_levels: (state) =>
    (state.testing ? makeRecording("", state.testing).levels : []).map((level) =>
      voice({ ...level, silent: state.scenario === "mic-silent" }, Date.now()),
    ),
  stop_mic_test: (state) => {
    state.testing = null;
    return null;
  },
  start_recording: (state, { title, sources, language }) => {
    if (state.recording) fail("invalid_state", "A recording is already in progress.");
    state.testing = null;
    state.recording = makeRecording(title, opened(state, sources), language);
    if (state.scenario === "mic-silent") state.recording.levels.forEach((level) => (level.silent = !isComputerLevel(level)));
    if (state.settings.liveTranscript && state.scenario !== "no-model") {
      state.live = { meetingId: "m-live", state: "starting", message: null, lines: [] };
    }
    run(state);
    state.settings.sources = microphonesOf(sources);
    bus.emit("settings-changed");
    return state.recording;
  },
  record_more: (state, { meetingId, sources }) => {
    if (state.recording) fail("invalid_state", "A recording is already in progress.");
    const meeting = found(state.meetings.find((m) => m.id === meetingId));
    if (meeting.origin !== "recorded") {
      fail("invalid_input", "A meeting that came from a file cannot be recorded further.");
    }
    if (!["ready", "needs_review", "completed"].includes(meeting.status)) {
      fail("invalid_state", "This meeting cannot be recorded further now.");
    }
    state.testing = null;
    // The time goes on where the meeting ended.
    state.recording = {
      ...makeRecording(meeting.title, opened(state, sources), meeting.language),
      meetingId,
      elapsedMs: meeting.durationMs,
    };
    run(state);
    return state.recording;
  },
  set_recording_language: (state, { language }) =>
    Object.assign(found(state.recording ?? undefined), { language }),
  set_recording_sources: (state, { sources }) => {
    if (state.computerPermission !== "granted" && sources.some(isComputer)) {
      fail("permission_denied", "Meeting Desk may not record the sound of this Mac.");
    }
    state.settings.sources = microphonesOf(sources);
    bus.emit("settings-changed");
    return Object.assign(found(state.recording ?? undefined), { sources, levels: makeLevels(sources) });
  },
  pause_recording: (state) => {
    found(state.recording ?? undefined).phase = "paused";
    tick(state);
    return null;
  },
  resume_recording: (state) => {
    found(state.recording ?? undefined).phase = "recording";
    tick(state);
    return null;
  },
  set_recording_muted: (state, { muted }) => {
    const live = found(state.recording ?? undefined);
    live.muted = muted;
    tick(state);
    return live;
  },
  stop_recording: (state) => {
    const { meetingId: id, title, elapsedMs } = found(state.recording ?? undefined);
    state.recording = null;
    const unsettled = state.live?.lines.filter((l) => !l.settled) ?? [];
    if (state.live) update(state.live, { lines: unsettled.map((l) => ({ ...l, settled: true })) });
    const earlier = state.meetings.find((m) => m.id === id);
    const template = found(state.meetings[0]);
    const meeting = earlier
      ? Object.assign(earlier, { durationMs: elapsedMs })
      : { ...template, id, title, durationMs: elapsedMs, speakerCount: 0, createdAtMs: Date.now() };
    if (!earlier) state.meetings.push(meeting);
    enqueue(state, id);
    bus.emit("recording-status", null);
    return meeting;
  },
  live_transcript: (state, { meetingId }) =>
    state.live?.meetingId === meetingId ? structuredClone(state.live) : savedWords(state, meetingId),
  early_notices: () => [],
  recording_status: (state) => {
    if (state.recording) run(state);
    return state.recording;
  },
};
