import { useCallback, useState } from "react";
import { usePolling } from "@/hooks/use-polling";
import { api } from "@/services/api";
import type { MicPermission } from "@/types";

/** Whether the sound of the Mac may be recorded, kept up to date while `active`. */
export function useComputerPermission(active: boolean) {
  const [permission, setPermission] = useState<MicPermission | null>(null);
  const refresh = useCallback(async () => {
    // Without an answer there is nothing to tell the person.
    await api.computerSoundPermission().then(setPermission, () => undefined);
  }, []);
  usePolling(refresh, active);
  return { permission, refresh };
}
