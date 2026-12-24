import { useEffect } from "react";
import { toggleSidebar } from "@/features/assistant/use-panel-space";
import { chooseAudio } from "@/features/import/receive";
import { toggleAssistant } from "@/stores/assistant";
import { go, startRecording, useNav } from "@/stores/nav";

const ACTIONS: Record<string, () => void> = {
  n: startRecording,
  o: () => void chooseAudio(),
  f: () => useNav.getState().requestSearch(),
  k: () => useNav.getState().open("search"),
  "[": () => useNav.getState().back(),
  "]": () => useNav.getState().forward(),
  j: toggleAssistant,
  b: toggleSidebar,
  ",": () => go({ name: "settings" }),
};

const DIALOG = '[role="dialog"], [role="alertdialog"]';

export function useShortcuts(): void {
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (!event.metaKey || event.shiftKey || event.altKey || event.ctrlKey) return;
      const action = ACTIONS[event.key.toLowerCase()];
      if (!action) return;
      event.preventDefault();
      // An open dialog keeps the keyboard.
      if (!document.querySelector(DIALOG)) action();
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);
}
