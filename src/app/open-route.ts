import { chooseAudio } from "@/features/import/receive";
import { expandAssistant } from "@/stores/assistant";
import { go, type SettingsTab, startRecording, useNav } from "@/stores/nav";

const SETTINGS_TABS: string[] = ["general", "recording", "privacy"];

/** Handles the string routes sent by the menu bar. Unknown routes are ignored. */
export function openRoute(path: string): void {
  const [name = "", detail] = path.replace(/^[#/]+/, "").split("/");
  switch (name) {
    case "meetings":
    case "queue":
    case "models":
    case "recording":
      go({ name });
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
      if (detail) go({ name: "transcript", id: detail });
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
