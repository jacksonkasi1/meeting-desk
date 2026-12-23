import { useEffect, useState } from "react";
import { latestOnly } from "@/lib/latest";
import { api } from "@/services/api";
import { useModels } from "@/stores/models";
import { attempt, notify } from "@/stores/toasts";
import type { LocalModels, ModelInfo } from "@/types";

const request = latestOnly();

/** Null when a newer look has begun meanwhile. */
async function look(): Promise<LocalModels | null> {
  const newest = request();
  const result = await api.localModels();
  return newest() ? result : null;
}

/** What decides which of the found models are still worth offering. */
const installedKey = (models: ModelInfo[] | null) =>
  models
    ?.filter((m) => m.status.kind === "installed")
    .map((m) => m.descriptor.id)
    .join();

/** Models of other apps on this Mac, looked for on opening and on request. */
export function useLocalModels() {
  const [found, setFound] = useState<LocalModels | null>(null);
  const [scanning, setScanning] = useState(false);
  const installed = useModels((s) => installedKey(s.models));

  useEffect(() => {
    if (installed === undefined) return;
    // Nobody asked for this one, so a failure stays quiet.
    look().then((result) => result && setFound(result), () => undefined);
  }, [installed]);

  const scan = async () => {
    setScanning(true);
    const result = await attempt(look);
    setScanning(false);
    if (!result) return;
    setFound(result);
    notify(scanSentence(result));
  };
  return { found, scanning, scan };
}

export function scanSentence({ models, unusableFrom }: LocalModels): string {
  if (models.length === 1) return "Found 1 model you can use";
  if (models.length > 1) return `Found ${models.length} models you can use`;
  if (unusableFrom.length > 0) return `No new models. ${onlyThereSentence(unusableFrom)}`;
  return "No new models from other apps on this Mac";
}

export const onlyThereSentence = (apps: string[]) =>
  `Other models of ${apps.join(" and ")} work only in that app.`;
