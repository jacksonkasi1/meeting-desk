import { useEffect } from "react";
import { type Resource, useResource } from "@/hooks/use-resource";
import { plural } from "@/lib/format";
import { api, on } from "@/services/api";
import type { SummaryBacklog } from "@/types";

/** Every step of every summary is announced; the count changes far less often. */
const CALM_MS = 500;

/** How many meetings have no summary, and how many of them are being worked on. */
export function useBacklog(): Resource<SummaryBacklog> {
  const resource = useResource(api.summaryBacklog, "summaries-changed", CALM_MS);
  const { reloadSoon } = resource;
  // Meetings come, go and get their words.
  useEffect(() => on("meetings-changed", reloadSoon), [reloadSoon]);
  return resource;
}

export function backlogText({ missing, waiting }: SummaryBacklog, recording: boolean): string {
  if (waiting === 0) return `${plural(missing, "meeting")} ${missing === 1 ? "has" : "have"} no summary yet`;
  if (recording) return `${plural(waiting, "summary", "summaries")} to write after the recording`;
  return `Summarising your meetings: ${waiting} left`;
}
