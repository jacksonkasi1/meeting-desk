import { useMemo } from "react";
import { useResource } from "@/hooks/use-resource";
import { api } from "@/services/api";
import type { MeetingListItem } from "@/types";
import { meetingsByDay } from "./days";

const EVERYTHING = { text: null, statuses: [], fromMs: null, toMs: null, folderId: null };
const load = () => api.listMeetings(EVERYTHING);

/** Every meeting there is in the app, by its day. Null until they are known. */
export function useDays(): Map<number, MeetingListItem[]> | null {
  const { data } = useResource(load, "meetings-changed");
  return useMemo(() => data && meetingsByDay(data), [data]);
}
