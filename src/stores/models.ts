import { create } from "zustand";
import { latestOnly } from "@/lib/latest";
import { api, toAppError } from "@/services/api";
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

/** True once models are known and no usable speech model is active. */
export const useSpeechModelMissing = () => useModels((s) => noneInUse(s.models, "speech_to_text"));

/** The same for summaries, which are optional: say so only where one is asked for. */
export const useSummaryModelMissing = () => useModels((s) => noneInUse(s.models, "summary"));

/** True once models are known and none can tell speakers apart. */
export const useSpeakerModelMissing = () =>
  useModels(
    (s) =>
      s.models !== null &&
      !s.models.some((m) => m.descriptor.purpose === "speaker_diarization" && usable(m)),
  );
