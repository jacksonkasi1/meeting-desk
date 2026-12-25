import { useCallback, useState } from "react";
import { useResource } from "@/hooks/use-resource";
import { api } from "@/services/api";
import { attempt } from "@/stores/toasts";

/** The dictations that were kept, the newest first, and what can be done with them. */
export function useDictations() {
  const [query, setQuery] = useState("");
  const wanted = query.trim();
  /** Whether there are any at all, which a search that finds nothing cannot say. */
  const [some, setSome] = useState(false);
  const load = useCallback(async () => {
    const found = await api.listDictations(wanted || undefined);
    if (!wanted || found.length > 0) setSome(found.length > 0);
    return found;
  }, [wanted]);
  // A new one arrives while the page is open.
  const { data, error, reload } = useResource(load, "dictations-changed");

  const remove = async (id: number) => {
    if ((await attempt(() => api.deleteDictation(id))) !== undefined) reload();
  };
  /** Rejects when it fails, for the question that asked. */
  const clear = async () => {
    await api.clearDictations();
    setQuery("");
    reload();
  };
  return { query, setQuery, wanted, found: data, error, reload, some, remove, clear };
}
