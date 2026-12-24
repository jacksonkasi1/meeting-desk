import { useState } from "react";
import { useResource } from "@/hooks/use-resource";
import { api } from "@/services/api";
import { useSettings } from "@/stores/settings";
import { attempt } from "@/stores/toasts";
import type { AiAppsAccess } from "@/types";

/** Some apps connect and leave several times in a row. */
const CALM_MS = 300;

/** What AI apps may do, how to connect them, and which are connected. */
export function useAiApps() {
  const { data: info, error, reload } = useResource(api.aiAppsInfo, "ai-apps-changed", CALM_MS);
  const [busy, setBusy] = useState(false);
  const change = async (access: AiAppsAccess) => {
    setBusy(true);
    // Shown only once it is true: this decides who can read the meetings.
    const settings = await attempt(() => api.setAiAppsAccess(access));
    if (settings) useSettings.setState({ settings });
    setBusy(false);
    reload();
  };
  return { info, error, busy, setAccess: (access: AiAppsAccess) => void change(access) };
}
