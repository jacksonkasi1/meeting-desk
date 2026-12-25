import type { Commands } from "./backend";
import { bus } from "./bus";
import { fail, found } from "./fail";
import type { State } from "./state";

const modelOf = (state: State, id: string) => found(state.models.find((m) => m.descriptor.id === id));

export const settingsCommands: Commands = {
  get_settings: (state) =>
    state.scenario === "boot-error"
      ? fail("encryption", "Meeting Desk could not unlock its database.", "Unlock your Mac's login keychain, then try again.")
      : state.settings,
  update_settings: (state, { settings }) => {
    state.settings = settings;
    bus.emit("settings-changed");
    return state.settings;
  },
  list_dictations: (state, { query }) => {
    const text = String(query ?? "").toLowerCase();
    return state.dictations.filter((d) => [d.text, d.spoken, d.app].some((part) => part?.toLowerCase().includes(text)));
  },
  dictation_times: () => [
    { atMs: 1_000, service: "codex", readyMs: 1340, firstWordsMs: 2420, lastWordsMs: 460, writingMs: 0, insertingMs: 90, correction: "unreadable" },
  ],
  delete_dictation: (state, { id }) => {
    state.dictations = state.dictations.filter((d) => d.id !== id);
    bus.emit("dictations-changed");
    return null;
  },
  clear_dictations: (state) => {
    state.dictations = [];
    bus.emit("dictations-changed");
    return null;
  },
  running_apps: () => [
    { app: "com.apple.mail", name: "Mail", icon: null },
    { app: "com.apple.Notes", name: "Notes", icon: null },
  ],
  dictation_corrected: () => true,
  corrected_word: (state) => state.corrected,
  system_info: (state) => state.info,
  choose_storage_folder: (state) => {
    state.settings.storagePath = state.info.storagePath = "/Volumes/Secure/Meetings";
    return state.settings;
  },
  list_models: (state) => state.models,
  download_model: (state, { id }) => {
    const model = modelOf(state, id);
    const totalBytes = model.descriptor.files.reduce((sum, f) => sum + f.bytes, 0);
    model.status = { kind: "downloading", receivedBytes: 0, totalBytes };
    bus.emit("models-changed");
    return null;
  },
  cancel_download: (state, { id }) => {
    modelOf(state, id).status = { kind: "notInstalled" };
    bus.emit("models-changed");
    return null;
  },
  import_model: (state) => state.imported,
  local_models: (state) => state.local,
  use_local_model: (state, { id }) => {
    const local = found(state.local.models.find((m) => m.id === id));
    const listed = state.models.find((m) => m.descriptor.name === local.name && m.status.kind === "notInstalled");
    if (listed) {
      Object.assign(listed, { status: { kind: "installed" }, diskBytes: local.bytes });
      for (const m of state.models) if (m.descriptor.purpose === local.purpose) m.active = m === listed;
      state.local = { ...state.local, models: state.local.models.filter((m) => m !== local) };
      bus.emit("models-changed");
      return listed;
    }
    const like = modelOf(state, "whisper-large-v3-q5");
    const added = {
      ...structuredClone(like),
      status: { kind: "installed" as const },
      active: true,
      unverified: true,
      descriptor: { ...like.descriptor, id: `imported-${id}`, name: `${local.name} (from ${local.app})` },
    };
    for (const other of state.models) if (other.descriptor.purpose === "speech_to_text") other.active = false;
    state.models.push(added);
    state.local = { ...state.local, models: state.local.models.filter((m) => m !== local) };
    bus.emit("models-changed");
    return added;
  },
  verify_model: () => null,
  reveal_model: () => null,
  activate_model: (state, { id }) => {
    const model = modelOf(state, id);
    for (const other of state.models) {
      if (other.descriptor.purpose === model.descriptor.purpose) other.active = other === model;
    }
    bus.emit("models-changed");
    return null;
  },
  unload_model: (state, { id }) => {
    modelOf(state, id).loaded = false;
    bus.emit("models-changed");
    return null;
  },
  remove_model: (state, { id }) => {
    const model = modelOf(state, id);
    const next = state.models.find(
      (m) => m !== model && m.descriptor.purpose === model.descriptor.purpose && m.status.kind === "installed",
    );
    if (model.active && next) Object.assign(next, { active: true });
    Object.assign(model, { active: model.active && !next, status: { kind: "notInstalled" }, loaded: false, diskBytes: 0 });
    bus.emit("models-changed");
    return null;
  },
};
