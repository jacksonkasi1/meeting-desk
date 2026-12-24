import { call } from "@/services/api";

export const windows = {
  /** `route` is read by `src/app/open-route.ts`. */
  openMain: (route: string | null) => call<null>("open_main", { route }),
  openQuickNotes: (id: string | null) => call<null>("open_quick_notes", { id }),
  /** Hides this small window at once. Its page ends some minutes later. */
  close: () => call<null>("close_window"),
  resizeQuickNotes: (large: boolean) => call<null>("resize_quick_notes", { large }),
  /** Makes this window the one that may write a text. The one before saves first. */
  claimNotes: (key: string) => call<null>("claim_notes", { key }),
  releaseNotes: (key: string) => call<null>("release_notes", { key }),
};
