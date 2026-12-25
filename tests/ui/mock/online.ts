import type { OnlineAppInfo } from "@/types";

// The names are invented for the interface.
export const makeOnlineApps = (): OnlineAppInfo[] => [
  {
    app: "codex",
    state: "ready",
    models: [
      { app: "codex", id: "gpt-6.3-astra", name: "GPT-6.3-Astra" },
      { app: "codex", id: "gpt-6.3-mini", name: "GPT-6.3-Mini" },
    ],
  },
  { app: "antigravity", state: "signed_out", models: [] },
];
