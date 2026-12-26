import { create } from "zustand";
import { useRecording } from "@/stores/recording";
import { useStarting } from "@/stores/starting";
import type { MeetingPart } from "@/types";

export type SettingsTab =
  | "general"
  | "recording"
  | "dictation"
  | "writing"
  | "dictionary"
  | "privacy"
  | "storage"
  | "apps";

/** The kinds of models, each a tab of AI Models. */
export type ModelSection = "speech" | "speakers" | "summaries" | "search";

export type Route =
  | { name: "meetings" }
  /** `part` and `startMs` lead to a place in it, as below. */
  | { name: "recording"; part?: MeetingPart; startMs?: number }
  /**
   * `find` is what a person searched for when they chose it. `part` and
   * `segmentId` lead to the place in it that a source or a link names.
   */
  | { name: "transcript"; id: string; find?: string; part?: MeetingPart; segmentId?: string }
  /** The Assistant on the whole page instead of beside one. */
  | { name: "assistant" }
  | { name: "queue" }
  /** What was dictated into other apps. */
  | { name: "dictations" }
  | { name: "trash" }
  /** `show` opens the tab of one kind of model. */
  | { name: "models"; show?: ModelSection }
  | { name: "settings"; tab?: SettingsTab };

export type AppDialog = "help" | "search" | null;

interface NavState {
  route: Route;
  /** Where a person was before the Assistant took the whole page. */
  before: Route;
  /** Where Back and Forward lead, the nearest last. */
  past: Route[];
  future: Route[];
  dialog: AppDialog;
  /** When Cmd+F was pressed, until the visible screen has focused its search. */
  searchRequestedAt: number | null;
  go: (route: Route) => void;
  back: () => void;
  forward: () => void;
  open: (dialog: AppDialog) => void;
  requestSearch: () => void;
}

/** Takes a route to another window and says whether it did. */
export type Navigator = (route: Route) => boolean;
/** One for the whole page, set when it starts: a small window shows few screens itself. */
let navigator: Navigator | null = null;
export const setNavigator = (next: Navigator | null) => void (navigator = next);

/** More steps than anyone takes back. */
const STEPS = 50;

/** A tab of Settings is not a step of its own, nor is following a link in the open meeting. */
const samePage = (a: Route, b: Route): boolean =>
  a.name === b.name && ("id" in a ? a.id : null) === ("id" in b ? b.id : null);

export const useNav = create<NavState>((set, get) => ({
  route: { name: "meetings" },
  before: { name: "meetings" },
  past: [],
  future: [],
  dialog: null,
  searchRequestedAt: null,
  go: (route) => {
    if (navigator?.(route)) return;
    set((s) => ({
      route,
      before: s.route.name === "assistant" ? s.before : s.route,
      ...(!samePage(s.route, route) && { past: [...s.past, s.route].slice(-STEPS), future: [] }),
    }));
  },
  back: () => {
    const { past, route, future } = get();
    const to = past.at(-1);
    if (to) set({ route: to, before: route, past: past.slice(0, -1), future: [...future, route] });
  },
  forward: () => {
    const { past, route, future } = get();
    const to = future.at(-1);
    if (to) set({ route: to, before: route, past: [...past, route], future: future.slice(0, -1) });
  },
  open: (dialog) => set({ dialog }),
  requestSearch: () => {
    // Only meetings and transcripts can be searched.
    if (get().route.name !== "transcript") get().go({ name: "meetings" });
    set({ searchRequestedAt: Date.now() });
  },
}));

export const go = (route: Route) => useNav.getState().go(route);

/** The place in a meeting that a source, a link or something dropped leads to. */
export interface MeetingPlace {
  part?: MeetingPart | null;
  segmentId?: string | null;
  /** Finds it in a recording, whose words have no passages yet. */
  startMs?: number | null;
}

/** Opens a meeting, on the recording page while it is being recorded. */
export function goToMeeting(id: string, { part, segmentId, startMs }: MeetingPlace = {}): void {
  const where = part ? { part } : {};
  if (useRecording.getState().status?.meetingId === id) {
    go({ name: "recording", ...where, ...(typeof startMs === "number" && { startMs }) });
  } else go({ name: "transcript", id, ...where, ...(segmentId && { segmentId }) });
}

/** Leaves the full screen of the Assistant for the page it was opened from. */
export function goBack(): void {
  const { before } = useNav.getState();
  const over = before.name === "recording" && !useRecording.getState().status;
  go(over ? { name: "meetings" } : before);
}

/** Records at once, or shows the recording that is already running. */
export function startRecording(): void {
  record();
}

/** Records at once under a name that is known already, such as that of an event in the Calendar. */
export function recordNamed(title: string): void {
  record(undefined, title);
}

/** Records a finished meeting further, in the same meeting. */
export function recordMore(meetingId: string): void {
  record(meetingId);
}

/** Starts again what did not start: a new recording, with the name it was to have, or more of the same meeting. */
export function startAgain(): void {
  const { meetingId, title } = useStarting.getState();
  record(meetingId ?? undefined, title ?? undefined);
}

function record(meetingId?: string, title?: string): void {
  go({ name: "recording" });
  if (useRecording.getState().status) return;
  // Permission can take a while. Nothing starts behind another screen's back.
  void useStarting.getState().begin(() => useNav.getState().route.name === "recording", meetingId, title);
}
