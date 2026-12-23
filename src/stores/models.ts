import { create } from "zustand";
import { latestOnly } from "@/lib/latest";
import { api, toAppError } from "@/services/api";
import type { AppError, ModelInfo } from "@/types";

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

/** True once models are known and no usable speech model is active. */
export const useSpeechModelMissing = () =>
  useModels(
    (s) =>
      s.models !== null &&
      !s.models.some((m) => m.descriptor.purpose === "speech_to_text" && m.active && usable(m)),
  );

/** True once models are known and none can tell speakers apart. */
export const useSpeakerModelMissing = () =>
  useModels(
    (s) =>
      s.models !== null &&
      !s.models.some((m) => m.descriptor.purpose === "speaker_diarization" && usable(m)),
  );
