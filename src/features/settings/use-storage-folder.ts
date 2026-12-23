import { useState } from "react";
import { api } from "@/services/api";
import { useSettings } from "@/stores/settings";
import { attempt } from "@/stores/toasts";

/** Asks for a new recordings folder, then shows it. */
export function useStorageFolder() {
  const load = useSettings((s) => s.load);
  const [choosing, setChoosing] = useState(false);
  const choose = async () => {
    setChoosing(true);
    const changed = await attempt(api.chooseStorageFolder);
    if (changed) await load();
    setChoosing(false);
  };
  return { choosing, choose };
}
