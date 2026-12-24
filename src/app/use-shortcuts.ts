import { useEffect } from "react";
import { chooseAudio } from "@/features/import/receive";
import { useLayout } from "@/stores/layout";
import { go, startRecording, useNav } from "@/stores/nav";

const ACTIONS: Record<string, () => void> = {
  n: startRecording,
  o: () => void chooseAudio(),
  f: () => useNav.getState().requestSearch(),
  b: () => useLayout.getState().toggleSidebar(),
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
