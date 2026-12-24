import { create } from "zustand";
import { useRecording } from "@/stores/recording";
import { useStarting } from "@/stores/starting";

export type SettingsTab = "general" | "recording" | "privacy";

export type Route =
  | { name: "meetings" }
  | { name: "recording" }
  /** `find` is what a person searched for when they chose it. */
  | { name: "transcript"; id: string; find?: string }
  | { name: "queue" }
  /** `show` scrolls to the models that write summaries. */
  | { name: "models"; show?: "summaries" }
  | { name: "settings"; tab?: SettingsTab };

export type AppDialog = "help" | null;

interface NavState {
  route: Route;
  dialog: AppDialog;
  /** When Cmd+F was pressed, until the visible screen has focused its search. */
  searchRequestedAt: number | null;
  go: (route: Route) => void;
  open: (dialog: AppDialog) => void;
  requestSearch: () => void;
}

export const useNav = create<NavState>((set) => ({
  route: { name: "meetings" },
  dialog: null,
  searchRequestedAt: null,
  go: (route) => set({ route }),
  open: (dialog) => set({ dialog }),
  requestSearch: () =>
    set((s) => ({
      // Only meetings and transcripts can be searched.
      route: s.route.name === "transcript" ? s.route : { name: "meetings" },
      searchRequestedAt: Date.now(),
    })),
}));

export const go = (route: Route) => useNav.getState().go(route);

/** Records at once, or shows the recording that is already running. */
export function startRecording(): void {
  go({ name: "recording" });
  if (useRecording.getState().status) return;
  // Permission can take a while. Nothing starts behind another screen's back.
  void useStarting.getState().begin(() => useNav.getState().route.name === "recording");
}
