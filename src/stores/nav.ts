import { create } from "zustand";
import { useRecording } from "@/stores/recording";
import { useStarting } from "@/stores/starting";

export type SettingsTab = "general" | "recording" | "privacy";

export type Route =
  | { name: "meetings" }
  | { name: "recording" }
  | { name: "transcript"; id: string }
  | { name: "queue" }
  | { name: "models" }
  | { name: "settings"; tab?: SettingsTab };

export type AppDialog = "import" | "help" | null;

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

const SETTINGS_TABS: string[] = ["general", "recording", "privacy"];

/** Handles the string routes sent by the menu bar. Unknown routes are ignored. */
export function openRoute(path: string): void {
  const { open } = useNav.getState();
  const [name = "", detail] = path.replace(/^[#/]+/, "").split("/");
  switch (name) {
    case "meetings":
    case "queue":
    case "models":
    case "recording":
      go({ name });
      break;
    case "settings":
      go(
        detail && SETTINGS_TABS.includes(detail)
          ? { name, tab: detail as SettingsTab }
          : { name },
      );
      break;
    case "meeting":
    case "transcript":
      if (detail) go({ name: "transcript", id: detail });
      break;
    case "record":
      startRecording();
      break;
    case "import":
    case "help":
      open(name);
      break;
  }
}
