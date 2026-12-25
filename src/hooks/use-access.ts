import { useCallback, useState } from "react";
import { usePolling } from "@/hooks/use-polling";
import { ACCESS, type Access } from "@/services/access";
import type { MicPermission } from "@/types";

/** What macOS allows, kept up to date while `active`. Reading it never asks the person. */
export function useAccess(access: Access, active = true) {
  const [permission, setPermission] = useState<MicPermission | null>(null);
  const refresh = useCallback(async () => {
    // Without an answer there is nothing to tell the person.
    await ACCESS[access].read().then(setPermission, () => undefined);
  }, [access]);
  usePolling(refresh, active);
  return { permission, refresh };
}
