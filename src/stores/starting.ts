import { create } from "zustand";
import { suggestedTitle } from "@/lib/format";
import { connectedSources } from "@/lib/sources";
import { api, toAppError } from "@/services/api";
import { useRecording } from "@/stores/recording";
import { useSettings } from "@/stores/settings";
import type { AppError, MicPermission } from "@/types";

/** Why a recording has not started. */
export type StartProblem =
  | { kind: "permission"; permission: Exclude<MicPermission, "granted"> }
  | { kind: "no-microphone" }
  | { kind: "error"; error: AppError };

interface StartingState {
  /** "asking" while macOS asks the person to allow the microphone. */
  phase: "idle" | "asking" | "starting";
  problem: StartProblem | null;
  /** Does nothing while a start is under way. `wanted` is asked just before recording. */
  begin: (wanted: () => boolean) => Promise<void>;
}

export const useStarting = create<StartingState>((set, get) => {
  const allowed = async (): Promise<MicPermission> => {
    const permission = await api.micPermission();
    if (permission !== "not_determined") return permission;
    set({ phase: "asking" });
    const answer = await api.requestMicPermission();
    set({ phase: "starting" });
    return answer;
  };

  /** Uses the microphones, language and title a person most likely wants. */
  const start = async (wanted: () => boolean): Promise<StartProblem | null> => {
    const permission = await allowed();
    if (permission !== "granted") return { kind: "permission", permission };
    if (!useSettings.getState().settings) await useSettings.getState().load();
    const { sources = [], defaultLanguage = null } = useSettings.getState().settings ?? {};
    const microphones = connectedSources(sources, await api.listInputDevices());
    if (microphones.length === 0) return { kind: "no-microphone" };
    if (!wanted()) return null;
    const status = await api.startRecording(suggestedTitle(), microphones, defaultLanguage);
    useRecording.getState().apply(status);
    return null;
  };

  return {
    phase: "idle",
    problem: null,
    begin: async (wanted) => {
      if (get().phase !== "idle") return;
      set({ phase: "starting", problem: null });
      const problem = await start(wanted).catch(
        (cause: unknown): StartProblem => ({ kind: "error", error: toAppError(cause) }),
      );
      set({ phase: "idle", problem });
    },
  };
});
