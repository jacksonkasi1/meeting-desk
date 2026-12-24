import { useCallback, useEffect } from "react";
import { type Resource, useResource } from "@/hooks/use-resource";
import { api, on } from "@/services/api";
import type { MeetingSummary } from "@/types";

/** A meeting's summary, and whether one is being written. */
export function useSummary(meetingId: string): Resource<MeetingSummary> {
  const load = useCallback(() => api.getSummary(meetingId), [meetingId]);
  const resource = useResource(load, "summaries-changed");
  const { reload } = resource;
  // A new transcript makes the summary out of date.
  useEffect(() => on("meetings-changed", reload), [reload]);
  return resource;
}
