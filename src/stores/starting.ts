import { create } from "zustand";
import { suggestedTitle } from "@/lib/format";
import { computerSource, connectedSources } from "@/lib/sources";
import { askFor, type RecordingAccess } from "@/services/access";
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
  asks: RecordingAccess;
  problem: StartProblem | null;
  /** The finished meeting the last start was to go on with, if it was one. */
  meetingId: string | null;
  /** The name the last start was to give a new meeting, if it had one. */
  title: string | null;
  /**
   * Does nothing while a start is under way. `wanted` is asked just before
   * recording. With `meetingId` that finished meeting is recorded further.
   * With `title` a new meeting has that name, as if a person had typed it.
   */
  begin: (wanted: () => boolean, meetingId?: string, title?: string) => Promise<void>;
}

export const useStarting = create<StartingState>((set, get) => {
  const allowed = async (access: RecordingAccess): Promise<MicPermission> => {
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
  const start = async (wanted: () => boolean, meetingId: string | null, title: string | null): Promise<StartProblem | null> => {
    const permission = await allowed("microphone");
    if (permission !== "granted") return { kind: "permission", permission };
    if (!useSettings.getState().settings) await useSettings.getState().load();
    const { sources = [], defaultLanguage = null } = useSettings.getState().settings ?? {};
    const microphones = connectedSources(sources, await api.listInputDevices());
    if (microphones.length === 0) return { kind: "no-microphone" };
    if (!wanted()) return null;
    const all = [...microphones, ...(await callSound())];
    if (!wanted()) return null;
    const status = meetingId
      ? await api.recordMore(meetingId, all)
      : await api.startRecording(title ?? suggestedTitle(), all, defaultLanguage);
    useRecording.getState().apply(status);
    // A name given on purpose is kept: none made from what is said replaces
    // it. The recording runs whether or not that could be noted.
    if (title && !meetingId) await api.renameMeeting(status.meetingId, title).catch(() => undefined);
    return null;
  };

  return {
    phase: "idle",
    asks: "microphone",
    problem: null,
    meetingId: null,
    title: null,
    begin: async (wanted, meetingId, title) => {
      if (get().phase !== "idle") return;
      const further = meetingId ?? null;
      const named = title?.trim() || null;
      set({ phase: "starting", problem: null, meetingId: further, title: named });
      const problem = await start(wanted, further, named).catch(
        (cause: unknown): StartProblem => ({ kind: "error", error: toAppError(cause) }),
      );
      set({ phase: "idle", problem });
    },
  };
});
