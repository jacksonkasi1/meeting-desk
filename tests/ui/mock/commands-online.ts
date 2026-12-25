import type { OnlineSettings } from "@/types";
import type { Commands } from "./backend";
import { bus } from "./bus";
import { fail } from "./fail";
import type { State } from "./state";

/** As the backend does: only models of connected apps, and nothing left on without one. */
function save(state: State, patch: Partial<OnlineSettings>) {
  const online = { ...state.settings.online, ...patch };
  if (online.assistant && !online.connected.includes(online.assistant.app)) online.assistant = null;
  online.summaries &&= online.assistant !== null;
  state.settings = { ...state.settings, online };
  bus.emit("settings-changed");
  return state.settings;
}

export const onlineCommands: Commands = {
  online_apps: (state) => structuredClone(state.onlineApps),
  connect_online_app: (state, { app }) => {
    const [first] = state.onlineApps.find((info) => info.app === app)?.models ?? [];
    if (!first) fail("invalid_state", "This app is not ready.", "Sign in there, then try again.");
    const others = state.settings.online.connected.filter((one) => one !== app);
    return save(state, { connected: [...others, app], assistant: first });
  },
  disconnect_online_app: (state, { app }) =>
    save(state, { connected: state.settings.online.connected.filter((one) => one !== app) }),
  choose_online_model: (state, { model }) => {
    const { assistant, summaries } = state.settings.online;
    return save(state, { assistant: model, summaries: summaries && assistant?.app === model?.app });
  },
  set_online_summaries: (state, { on }) => save(state, { summaries: on }),
  open_online_app: () => null,
};
