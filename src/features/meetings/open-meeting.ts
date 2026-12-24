import { go } from "@/stores/nav";
import type { Meeting } from "@/types";

export const openMeeting = ({ id, status }: Meeting, find?: string) =>
  go(status === "recording" ? { name: "recording" } : { name: "transcript", id, ...(find && { find }) });
