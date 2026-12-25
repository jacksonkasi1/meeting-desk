import { useModels } from "@/stores/models";
import { useSettings } from "@/stores/settings";
import type { ModelInfo, OnlineSettings } from "@/types";
import { assistantReadiness, type Readiness, wordsReadiness } from "./readiness";

const NONE: ModelInfo[] = [];
const WAITING: Readiness = { state: "missing", text: "" };

function useReadiness(of: (models: ModelInfo[], online: OnlineSettings) => Readiness): Readiness {
  const models = useModels((s) => s.models ?? NONE);
  const online = useSettings((s) => s.settings?.online);
  return online ? of(models, online) : WAITING;
}

export const useWordsReadiness = () => useReadiness(wordsReadiness);
export const useAssistantReadiness = () => useReadiness(assistantReadiness);

/** The models a person chooses among. Those that come with the app are not shown. */
export const useListedModels = () => useModels((s) => s.models ?? NONE).filter((m) => !m.descriptor.bundled);
