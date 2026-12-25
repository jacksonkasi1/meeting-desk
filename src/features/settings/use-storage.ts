import { useEffect } from "react";
import { useResource } from "@/hooks/use-resource";
import { api, type ChangeEvent, on } from "@/services/api";
import { notify } from "@/stores/toasts";
import type { StorageKind } from "@/types";
import { cleanedSentence } from "./storage-kinds";

/** Besides those on meetings. */
const CHANGES: ChangeEvent[] = [
  "models-changed",
  "jobs-changed",
  "quick-notes-changed",
  "search-index-changed",
  "settings-changed",
];
/** Cleaning and downloads tell of every step. */
const CALM_MS = 400;

/** The figures, kept fresh, and cleaning. */
export function useStorage() {
  const { data, error, reload, reloadSoon } = useResource(api.storageReport, "meetings-changed", CALM_MS);
  useEffect(() => {
    const stops = CHANGES.map((event) => on(event, reloadSoon));
    return () => stops.forEach((stop) => stop());
  }, [reloadSoon]);

  /** Rejects when nothing could be cleaned. */
  const clean = async (kind: StorageKind) => {
    try {
      notify(cleanedSentence(kind, await api.cleanStorage(kind)));
    } finally {
      reload();
    }
  };
  return { report: data, error, reload, clean };
}
