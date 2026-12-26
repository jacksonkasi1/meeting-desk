import type { OnlineSettings, VoiceService } from "@/types";
import type { Commands } from "./backend";
import { bus } from "./bus";
import { fail } from "./fail";
import type { State } from "./state";

// Invented, and drawn so that the place of an icon is never empty in a preview.
const tile = (color: string) =>
  `data:image/svg+xml,${encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20"><rect width="20" height="20" rx="5" fill="${color}"/><circle cx="10" cy="10" r="4" fill="white"/></svg>`)}`;

const SERVICES: VoiceService[] = ["codex", "deepgram", "openai"];

/** As the backend does: only models of connected apps, and nothing left on without one. */
function save(state: State, patch: Partial<OnlineSettings>) {
  const online = { ...state.settings.online, ...patch };
  if (online.assistant && !online.connected.includes(online.assistant.app)) online.assistant = null;
  if (online.voice === "codex" && !online.connected.includes("codex")) online.voice = null;
  online.summaries &&= online.assistant !== null;
  online.rewrites &&= online.assistant !== null;
  online.pictures &&= online.assistant?.app === "codex";
  state.settings = { ...state.settings, online };
  bus.emit("settings-changed");
  return state.settings;
}

export const onlineCommands: Commands = {
  online_apps: (state) => structuredClone(state.onlineApps),
  online_app_icons: () => ({ codex: tile("#2d2d30"), antigravity: tile("#3b6fd9") }),
  connect_online_app: (state, { app }) => {
    const [first] = state.onlineApps.find((info) => info.app === app)?.models ?? [];
    if (!first) fail("invalid_state", "This app is not ready.", "Sign in there, then try again.");
    const others = state.settings.online.connected.filter((one) => one !== app);
    return save(state, { connected: [...others, app], assistant: first, summaries: true, pictures: true });
  },
  disconnect_online_app: (state, { app }) =>
    save(state, { connected: state.settings.online.connected.filter((one) => one !== app) }),
  choose_online_model: (state, { model }) => {
    const { assistant, summaries, pictures } = state.settings.online;
    const same = assistant?.app === model?.app;
    return save(state, { assistant: model, summaries: summaries && same, pictures: pictures && same });
  },
  set_online_summaries: (state, { on }) => save(state, { summaries: on }),
  set_online_pictures: (state, { on }) => save(state, { pictures: on }),
  open_online_app: () => null,
  voice_services: (state) =>
    SERVICES.map((service) => ({
      service,
      ready: service === "codex" ? state.settings.online.connected.includes("codex") : state.voiceKeys.has(service),
    })),
  choose_voice_service: (state, { service }) => {
    if (service && state.settings.blockNetwork) fail("network", "Internet access is blocked.");
    if (service && service !== "codex" && !state.voiceKeys.has(service)) fail("invalid_state", "There is no key.");
    return save(state, { voice: service });
  },
  save_voice_key: (state, { service, key }) => {
    if (key === "wrong") fail("permission_denied", "Deepgram did not accept your key.");
    state.voiceKeys.add(service);
    bus.emit("settings-changed");
    return null;
  },
  remove_voice_key: (state, { service }) => {
    state.voiceKeys.delete(service);
    return save(state, state.settings.online.voice === service ? { voice: null } : {});
  },
};
