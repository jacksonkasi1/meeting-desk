import { useEffect } from "react";
import { isInUse } from "@/features/models/model-facts";
import { api } from "@/services/api";
import { useModels } from "@/stores/models";
import { useSetup } from "@/stores/setup";
import { attempt } from "@/stores/toasts";
import type { ModelInfo } from "@/types";

const usedFor = (models: ModelInfo[], { descriptor }: ModelInfo) =>
  models.some((other) => other.descriptor.purpose === descriptor.purpose && isInUse(other));

/**
 * A model whose download a person starts in the setup is used once it is ready,
 * if nothing did that work before. Whoever has one in use keeps it, and the
 * button. Downloads started anywhere else are left alone. Once in the window,
 * so that a download can end after the setup was closed.
 */
export function useAutoUse(): void {
  useEffect(() => {
    /** By id: whether nothing of its kind was in use when the download began. */
    const started = new Map<string, boolean>();
    let before = useModels.getState().models;
    return useModels.subscribe(({ models }) => {
      const earlier = before;
      before = models;
      if (!models || !earlier || models === earlier) return;
      for (const model of models) {
        const { id } = model.descriptor;
        const was = earlier.find((other) => other.descriptor.id === id)?.status.kind;
        const now = model.status.kind;
        if (now === "downloading" && (was === "notInstalled" || was === "failed")) {
          // Only what is started in the setup. It may end after the setup has closed.
          const inSetup = useSetup.getState().step !== null;
          if (inSetup && !started.has(id)) started.set(id, !usedFor(earlier, model));
        } else if (now === "notInstalled") {
          started.delete(id);
        } else if (now === "installed" && started.has(id)) {
          const free = started.get(id) && !usedFor(models, model);
          started.delete(id);
          if (free) void attempt(() => api.activateModel(id));
        }
      }
    });
  }, []);
}
