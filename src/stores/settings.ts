import { create } from "zustand";
import { latestOnly } from "@/lib/latest";
import { api, toAppError } from "@/services/api";
import { notifyError } from "@/stores/toasts";
import type { AppError, Settings, SystemInfo } from "@/types";

interface SettingsState {
  settings: Settings | null;
  info: SystemInfo | null;
  error: AppError | null;
  load: () => Promise<void>;
  update: (patch: Partial<Settings>) => Promise<boolean>;
}

// update_settings replaces every field, so saves run in order, each starting
// from what is saved by then.
let saves: Promise<unknown> = Promise.resolve();

const request = latestOnly();

export const useSettings = create<SettingsState>((set, get) => ({
  settings: null,
  info: null,
  error: null,
  load: async () => {
    const newest = request();
    try {
      const settings = await api.getSettings();
      if (newest()) set({ settings, error: null });
    } catch (cause) {
      if (newest()) set({ error: toAppError(cause) });
      return;
    }
    // The app is usable without these details, so a failure is not fatal.
    await api.systemInfo().then((info) => set({ info }), () => undefined);
  },
  update: (patch) => {
    const save = saves.then(async () => {
      const before = get().settings;
      if (!before) return false;
      set({ settings: { ...before, ...patch } });
      try {
        // Something else may have saved since this page read its settings,
        // such as the microphones of a recording begun from the menu bar.
        const latest = await api.getSettings();
        const saved = await api.updateSettings({ ...latest, ...patch });
        request(); // An answer from before the save is out of date.
        set({ settings: saved });
        return true;
      } catch (cause) {
        set({ settings: before });
        notifyError(toAppError(cause));
        return false;
      }
    });
    saves = save;
    return save;
  },
}));

/** Quitting or a crash would lose a recording that is not transcribed yet. */
export const useMemoryOnly = () => useSettings((s) => s.settings?.recovery === "memory_only");
