import { chooseAudio } from "@/features/import/receive";
import { expandAssistant } from "@/stores/assistant";
import { go, type SettingsTab, startRecording, useNav } from "@/stores/nav";
import type { MeetingPart } from "@/types";

const SETTINGS_TABS: string[] = ["general", "recording", "dictation", "writing", "dictionary", "privacy", "storage", "apps"];

const PARTS: string[] = ["notes", "transcript", "summary"];

const placeOf = (part?: string): { part?: MeetingPart } =>
  part && PARTS.includes(part) ? { part: part as MeetingPart } : {};

/** Handles the string routes sent by the menu bar and the small windows (`route-path.ts`). Unknown routes are ignored. */
export function openRoute(path: string): void {
  const [name = "", detail, more, last] = path.replace(/^[#/]+/, "").split("/");
  switch (name) {
    case "meetings":
    case "queue":
    case "dictations":
    case "trash":
      go({ name });
      break;
    case "models":
      go(detail === "summaries" ? { name, show: detail } : { name });
      break;
    case "recording":
      go({ name, ...placeOf(detail), ...(more && { startMs: Number(more) }) });
      break;
    case "settings":
      go(
        detail && SETTINGS_TABS.includes(detail)
          ? { name, tab: detail as SettingsTab }
          : { name },
      );
      break;
    case "meeting":
    case "transcript":
      if (detail) go({ name: "transcript", id: detail, ...placeOf(more), ...(last && { segmentId: last }) });
      break;
    case "assistant":
      expandAssistant();
      break;
    case "record":
      startRecording();
      break;
    case "import":
      void chooseAudio();
      break;
    case "help":
      useNav.getState().open("help");
      break;
  }
}
