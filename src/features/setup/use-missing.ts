import { useEffect, useState } from "react";
import { api } from "@/services/api";
import { useModels } from "@/stores/models";
import type { SetupStep } from "@/stores/setup";
import type { MicPermission } from "@/types";
import { useWordsReadiness } from "./use-readiness";

export interface Missing {
  /** As it reads after "Still to set up:". */
  what: string;
  step: SetupStep;
}

/**
 * What recording and dictation cannot do without and do not have yet. Looked
 * at when the window comes forward, not all the time.
 */
export function useMissing(): Missing[] {
  const [microphone, setMicrophone] = useState<MicPermission | null>(null);
  useEffect(() => {
    // Without an answer nothing is said to be missing.
    const look = () => void api.micPermission().then(setMicrophone, () => undefined);
    look();
    window.addEventListener("focus", look);
    return () => window.removeEventListener("focus", look);
  }, []);
  const known = useModels((s) => s.models !== null);
  const words = useWordsReadiness();
  const missing: Missing[] = [];
  if (microphone && microphone !== "granted") missing.push({ what: "the microphone", step: "permissions" });
  if (known && words.state === "missing") missing.push({ what: "who writes down your words", step: "words" });
  return missing;
}
