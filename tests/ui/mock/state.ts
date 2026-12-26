import type { ConnectedAiApp, AccessibilityState, Dictation, DictationStatus, DictionaryWord, Folder, InputDevice, Job, LiveLine, LiveTranscript, LocalModels, ModelInfo, MeetingSummary, MicPermission, RecordingStatus, SummaryBacklog, TrackLevel, TrackSource, Transcript, TrashedMeeting, VoiceService } from "@/types";
import type { NoteNode } from "@/lib/note-blocks";
import { computerSource, isComputer } from "@/lib/sources";
import { makeAssistant } from "./assistant";
import { makeFloatStatus } from "./commands-floating";
import type { SavedVersion } from "./commands-transcript";
import { saidBefore } from "./live";
import { makeJobs, makeMeetings } from "./meetings";
import { makeModels, makeSettings, makeSystemInfo } from "./models";
import { makeNotes, PICTURE, PICTURE_URL } from "./notes";
import { makeOnlineApps } from "./online";
import { makeQuick } from "./quick-notes";
import { SUMMARIES } from "./summaries";
import { makeTranscript } from "./transcripts";

export type Scenario =
  | "default"
  | "empty"
  | "new"
  | "recording"
  | "warnings"
  | "live"
  | "live-starting"
  | "live-behind"
  | "live-off"
  | "mic-denied"
  | "mic-new"
  | "mic-silent"
  | "mic-one"
  | "mic-none"
  | "call-denied"
  | "no-model"
  | "no-speaker-model"
  | "speaker-model-added"
  | "offline"
  | "disk-missing"
  | "boot-error"
  | "summary"
  | "summary-short"
  | "summary-outdated"
  | "summary-rewriting"
  | "summary-waiting"
  | "summary-writing"
  | "summary-failed"
  | "no-summary-model"
  | "summaries-missing"
  | "index-building"
  | "no-search-model"
  | "summaries-running"
  | "notes"
  | "quick-notes"
  | "dictations"
  | "dictations-off"
  | "mac-calendar"
  | "mac-calendar-denied"
  | "assistant"
  | "assistant-empty"
  | "assistant-writing"
  | "assistant-failed"
  | "assistant-changes";

const SAID = [
  ["Mail", "Thanks for the quick answer. Tuesday at ten works for me.", "uh thanks for the quick answer tuesday at ten works for me"],
  ["Notes", "Ideas for the workshop:\n- start with the customer story\n- keep the demo under five minutes", null],
  [null, "Can you send me the numbers for the third quarter?", null],
  ["Messages", "On my way, ten minutes.", null],
] as const;

/** Enough for a list that is drawn in steps, over several days. */
function makeDictations(): Dictation[] {
  const now = Date.now();
  return Array.from({ length: 90 }, (_, i) => {
    const [app, text, spoken] = SAID[i % SAID.length] ?? SAID[0];
    return { id: 90 - i, createdAtMs: now - i * 5 * 3_600_000 - 600_000, app, text, spoken };
  });
}

const DEVICES: InputDevice[] = [
  { id: "builtin", name: "MacBook Pro Microphone", channels: 1, isDefault: true },
  { id: "usb", name: "USB audio interface", channels: 2, isDefault: false },
  { id: "headset", name: "Headset", channels: 1, isDefault: false },
];

export const makeLevels = (sources: TrackSource[]): TrackLevel[] =>
  sources.map((source, index) => ({
    index,
    label: isComputer(source) ? "Computer sound" : DEVICES.find((d) => d.id === source.deviceId)?.name ?? "Microphone",
    rmsDb: -90,
    peakDb: -90,
    clipping: false,
    silent: false,
    connected: true,
  }));

export function makeRecording(title: string, sources: TrackSource[], language: string | null = null): RecordingStatus {
  return {
    meetingId: "m-live",
    title,
    phase: "recording",
    muted: false,
    elapsedMs: 0,
    language,
    sources,
    levels: makeLevels(sources),
    blocksWritten: 0,
    freeBytes: 212_000_000_000,
    warnings: [],
  };
}

export function makeState(scenario: Scenario) {
  const empty = scenario === "empty" || scenario === "new";
  const meetings = empty ? [] : makeMeetings();
  const state = {
    scenario,
    meetings,
    folders: (empty ? [] : [{ id: "f-risk", name: "Risk committee", icon: "target", color: "purple" }, { id: "f-hiring", name: "Hiring", icon: "users", color: "teal" }]) as Omit<Folder, "meetingCount">[],
    /** The last deleted first. */
    trash: [] as TrashedMeeting[],
    trashedJobs: [] as Job[],
    jobs: empty ? [] : makeJobs(meetings),
    models: makeModels(),
    /** Meetings in the index for searching by meaning. */
    indexed: scenario === "index-building" ? 3 : scenario === "no-search-model" ? 0 : meetings.length,
    /** What choosing a file brings. */
    imported: null as ModelInfo | null,
    local: { models: [], unusableFrom: [] } as LocalModels,
    settings: makeSettings(),
    aiApps: [] as ConnectedAiApp[],
    onlineApps: makeOnlineApps(),
    /** Services whose key is saved. */
    voiceKeys: new Set<VoiceService>(),
    info: makeSystemInfo(),
    devices: structuredClone(DEVICES),
    permission: "granted" as MicPermission,
    computerPermission: "granted" as MicPermission,
    /** Whether macOS lets the Calendar of the Mac be read. */
    calendarPermission: (scenario === "mac-calendar" ? "granted" : scenario === "mac-calendar-denied" ? "denied" : "not_determined") as MicPermission,
    /** The main window fills the screen. */
    fullScreen: false,
    testing: null as TrackSource[] | null,
    recording: null as RecordingStatus | null,
    live: null as LiveTranscript | null,
    /** The words heard while recording that the database still has, by meeting. */
    savedWords: new Map<string, LiveLine[]>(),
    transcripts: new Map<string, Transcript>(),
    undo: new Map<string, Transcript[]>(),
    versions: new Map<string, SavedVersion[]>(),
    summaries: new Map<string, MeetingSummary>(),
    backlog: {
      missing: scenario === "summaries-missing" ? 12 : 0,
      waiting: scenario === "summaries-running" ? 9 : 0,
    } as SummaryBacklog,
    notes: new Map<string, NoteNode>(scenario === "notes" ? [["m-review", makeNotes()], ["m-live", makeNotes()]] : []),
    quick: makeQuick(scenario === "quick-notes"),
    pictures: new Map<string, string>([[PICTURE.id, PICTURE_URL]]),
    assistant: makeAssistant(scenario),
    accessibility: { allowed: false, wasAllowed: false } as AccessibilityState,
    float: makeFloatStatus(),
    dictation: { phase: "idle" } as DictationStatus,
    /** Whether the floating control asked, and not a text of the window. */
    dictatingFloat: false,
    said: "",
    dictations: [] as Dictation[],
    /** What Rust finds worth keeping after a correction. */
    corrected: null as DictionaryWord | null,
  };
  const summary = SUMMARIES[scenario]?.();
  if (summary) state.summaries.set(summary.meetingId, summary);
  if (scenario === "no-summary-model") {
    for (const model of state.models) {
      if (model.descriptor.purpose !== "summary") continue;
      Object.assign(model, { status: { kind: "notInstalled" }, loaded: false, diskBytes: 0 });
    }
  }
  if (scenario === "no-search-model") {
    for (const model of state.models) {
      if (model.descriptor.purpose !== "search") continue;
      Object.assign(model, { status: { kind: "notInstalled" }, active: false, diskBytes: 0 });
    }
  }
  // Somebody who has just installed the app: nothing downloaded, nothing allowed.
  if (scenario === "new") {
    for (const model of state.models) {
      if (model.descriptor.bundled) continue;
      Object.assign(model, { status: { kind: "notInstalled" }, active: false, loaded: false, unverified: false, diskBytes: 0 });
    }
    state.permission = state.computerPermission = "not_determined";
  }
  if (scenario === "dictations" || scenario === "dictations-off") state.dictations = makeDictations();
  if (scenario === "dictations-off") state.settings.dictationHistory = false;
  if (scenario === "mic-denied") state.permission = "denied";
  if (scenario === "call-denied") state.computerPermission = "denied";
  if (scenario === "mic-new") state.permission = "not_determined";
  if (scenario === "mic-one") state.devices.length = 1;
  if (scenario === "mic-none") state.devices.length = 0;
  if (scenario === "no-speaker-model" || scenario === "speaker-model-added") {
    for (const model of state.models) {
      if (scenario === "speaker-model-added") break;
      if (model.descriptor.purpose !== "speaker_diarization") continue;
      Object.assign(model, { status: { kind: "notInstalled" }, active: false, loaded: false, diskBytes: 0 });
    }
    const made = state.meetings.find((m) => m.id === "m-ready");
    if (made) Object.assign(made, { speakerModel: null, speakerCount: 0 });
  }
  if (scenario === "offline") state.settings.blockNetwork = true;
  if (scenario.startsWith("mac-calendar")) state.settings.macCalendar = true;
  if (scenario === "disk-missing") {
    state.info.storageAvailable = false;
    state.settings.storagePath = "/Volumes/Secure/Meetings";
    state.info.storagePath = "/Volumes/Secure/Meetings";
  }
  if (scenario === "no-model") {
    state.settings.recovery = "memory_only";
    for (const model of state.models) {
      if (model.descriptor.bundled) continue;
      Object.assign(model, { status: { kind: "notInstalled" }, active: false, loaded: false });
    }
  }
  const live = scenario.startsWith("live") || scenario === "notes";
  const troubled = scenario === "warnings" || scenario === "live-behind";
  if (scenario === "recording" || live || troubled) {
    state.settings.liveTranscript = live;
    const ids = troubled ? ["builtin", "usb", "headset"] : ["builtin"];
    const microphones = ids.map((deviceId) => ({ deviceId, separateChannels: false, participant: null }));
    const sources = [...microphones, computerSource()];
    state.recording = { ...makeRecording("Board preparation", sources), elapsedMs: 754_000 };
  }
  if (live) {
    const mode = { "live-starting": "starting", "live-behind": "behind", "live-off": "off" } as const;
    state.live = {
      meetingId: "m-live",
      state: mode[scenario as keyof typeof mode] ?? "on",
      message:
        scenario === "live-off"
          ? "Live words stopped because this Mac cannot keep up with the chosen speech model. The recording is not affected."
          : null,
      lines: ["live", "live-behind", "notes"].includes(scenario) ? saidBefore(28, 750_000) : [],
    };
    state.info.liveTranscriptSupported = scenario !== "live-off";
  }
  if (troubled && state.recording) {
    Object.assign(state.recording.levels[1] ?? {}, { connected: false });
    Object.assign(state.recording.levels[2] ?? {}, { silent: true });
    state.recording.freeBytes = 1_900_000_000;
    state.recording.warnings = [
      "USB audio interface was disconnected. Recording continues with the other microphones.",
      "This disk has less than 2 GB free. Free some space soon, or the recording will stop.",
    ];
  }
  return state;
}

export type State = ReturnType<typeof makeState>;

export function transcriptOf(state: State, meetingId: string): Transcript | undefined {
  const known = state.transcripts.get(meetingId);
  if (known) return known;
  const meeting = state.meetings.find((m) => m.id === meetingId);
  if (!meeting) return undefined;
  const made = makeTranscript(meeting);
  state.transcripts.set(meetingId, made);
  return made;
}
