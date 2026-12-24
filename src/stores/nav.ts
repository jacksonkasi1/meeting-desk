import { create } from "zustand";
import { useRecording } from "@/stores/recording";
import { useStarting } from "@/stores/starting";
import type { MeetingPart } from "@/types";

export type SettingsTab = "general" | "recording" | "privacy";

export type Route =
  | { name: "meetings" }
  | { name: "recording" }
  /**
   * `find` is what a person searched for when they chose it. `part` and
   * `segmentId` lead to the place in it that a source or a link names.
   */
  | { name: "transcript"; id: string; find?: string; part?: MeetingPart; segmentId?: string }
  /** The Assistant on the whole page instead of beside one. */
  | { name: "assistant" }
  | { name: "queue" }
  /** `show` scrolls to the models that write summaries. */
  | { name: "models"; show?: "summaries" }
  | { name: "settings"; tab?: SettingsTab };

export type AppDialog = "help" | null;

interface NavState {
  route: Route;
  /** Where a person was before the Assistant took the whole page. */
  before: Route;
  dialog: AppDialog;
  /** When Cmd+F was pressed, until the visible screen has focused its search. */
  searchRequestedAt: number | null;
  go: (route: Route) => void;
  open: (dialog: AppDialog) => void;
  requestSearch: () => void;
}

export const useNav = create<NavState>((set) => ({
  route: { name: "meetings" },
  before: { name: "meetings" },
  dialog: null,
  searchRequestedAt: null,
  go: (route) =>
    set((s) => ({ route, before: s.route.name === "assistant" ? s.before : s.route })),
  open: (dialog) => set({ dialog }),
  requestSearch: () =>
    set((s) => ({
      // Only meetings and transcripts can be searched.
      route: s.route.name === "transcript" ? s.route : { name: "meetings" },
      searchRequestedAt: Date.now(),
    })),
}));

export const go = (route: Route) => useNav.getState().go(route);

/** Leaves the full screen of the Assistant for the page it was opened from. */
export function goBack(): void {
  const { before } = useNav.getState();
  const over = before.name === "recording" && !useRecording.getState().status;
  go(over ? { name: "meetings" } : before);
}

/** Records at once, or shows the recording that is already running. */
export function startRecording(): void {
  go({ name: "recording" });
  if (useRecording.getState().status) return;
  // Permission can take a while. Nothing starts behind another screen's back.
  void useStarting.getState().begin(() => useNav.getState().route.name === "recording");
}
