import { create } from "zustand";
import { latestOnly } from "@/lib/latest";
import { takesFiles } from "@/lib/voice-services";
import { api, toAppError } from "@/services/api";
import { useSettings } from "@/stores/settings";
import type { AppError, ModelInfo, ModelPurpose } from "@/types";

interface ModelsState {
  models: ModelInfo[] | null;
  error: AppError | null;
  load: () => Promise<void>;
}

const request = latestOnly();

export const useModels = create<ModelsState>((set) => ({
  models: null,
  error: null,
  load: async () => {
    const newest = request();
    try {
      const models = await api.listModels();
      if (newest()) set({ models, error: null });
    } catch (cause) {
      if (newest()) set({ error: toAppError(cause) });
    }
  },
}));

// Checking its files does not make a model unusable.
const usable = ({ status }: ModelInfo) => status.kind === "installed" || status.kind === "verifying";

const noneInUse = (models: ModelInfo[] | null, purpose: ModelPurpose) =>
  models !== null && !models.some((m) => m.descriptor.purpose === purpose && m.active && usable(m));

/**
 * True once models are known and nothing can write a transcript: no usable
 * speech model is active, and no service that does it for all of them is chosen.
 */
export function useSpeechModelMissing(): boolean {
  const online = useSettings((s) => {
    const voice = s.settings?.online.voice;
    return !!voice && takesFiles(voice);
  });
  return useModels((s) => noneInUse(s.models, "speech_to_text")) && !online;
}

/** The same for the model on this Mac that writes. Dictated text is only ever given to this one. */
export const useLocalWriterMissing = () => useModels((s) => noneInUse(s.models, "summary"));

/** Whether nothing can write summaries. They are optional: say so only where one is asked for. */
export function useSummaryModelMissing(): boolean {
  const online = useSettings((s) => !!s.settings?.online.assistant && s.settings.online.summaries);
  return useLocalWriterMissing() && !online;
}

/** Whether nothing can answer in the Assistant. */
export function useAssistantModelMissing(): boolean {
  const online = useSettings((s) => !!s.settings?.online.assistant);
  return useLocalWriterMissing() && !online;
}

/** True once models are known and none can tell speakers apart. */
export const useSpeakerModelMissing = () =>
  useModels(
    (s) =>
      s.models !== null &&
      !s.models.some((m) => m.descriptor.purpose === "speaker_diarization" && usable(m)),
  );
