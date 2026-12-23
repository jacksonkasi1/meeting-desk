import { create } from "zustand";
import { suggestedTitle } from "@/lib/format";
import { computerSource, connectedSources } from "@/lib/sources";
import { type Access, askFor } from "@/services/access";
import { api, toAppError } from "@/services/api";
import { useRecording } from "@/stores/recording";
import { useSettings } from "@/stores/settings";
import type { AppError, MicPermission, TrackSource } from "@/types";

/** Why a recording has not started. */
export type StartProblem =
  | { kind: "permission"; permission: Exclude<MicPermission, "granted"> }
  | { kind: "no-microphone" }
  | { kind: "error"; error: AppError };

interface StartingState {
  /** "asking" while macOS asks the person to allow what `asks` names. */
  phase: "idle" | "asking" | "starting";
  asks: Access;
  problem: StartProblem | null;
  /** Does nothing while a start is under way. `wanted` is asked just before recording. */
  begin: (wanted: () => boolean) => Promise<void>;
}

export const useStarting = create<StartingState>((set, get) => {
  const allowed = async (access: Access): Promise<MicPermission> => {
    const answer = await askFor(access, () => set({ phase: "asking", asks: access }));
    set({ phase: "starting" });
    return answer;
  };

  /** Never a reason not to record: the microphones are worth having alone. */
  const callSound = async (): Promise<TrackSource[]> => {
    if (!useSettings.getState().settings?.computerSound) return [];
    const permission = await allowed("computer").catch(() => "denied");
    return permission === "granted" ? [computerSource()] : [];
  };

  /** Uses the microphones, language and title a person most likely wants. */
  const start = async (wanted: () => boolean): Promise<StartProblem | null> => {
    const permission = await allowed("microphone");
    if (permission !== "granted") return { kind: "permission", permission };
    if (!useSettings.getState().settings) await useSettings.getState().load();
    const { sources = [], defaultLanguage = null } = useSettings.getState().settings ?? {};
    const microphones = connectedSources(sources, await api.listInputDevices());
    if (microphones.length === 0) return { kind: "no-microphone" };
    if (!wanted()) return null;
    const all = [...microphones, ...(await callSound())];
    if (!wanted()) return null;
    const status = await api.startRecording(suggestedTitle(), all, defaultLanguage);
    useRecording.getState().apply(status);
    return null;
  };

  return {
    phase: "idle",
    asks: "microphone",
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
