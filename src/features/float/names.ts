import { clock } from "@/lib/format";
import type { FloatAction, FloatRecording, FloatStatus } from "@/types";

/** What a button does now. A running recording is only opened, never stopped. */
export function actionName(action: FloatAction, recording: FloatRecording | null): string {
  switch (action) {
    case "dictate":
      return "Dictate";
    case "notetaker":
      return recording ? "Open Notetaker" : "Start Notetaker";
    case "quick_notes":
      return "Quick Notes";
  }
}

/** Only a shortcut that works now. */
export const shortcutOf = (action: FloatAction, { shortcuts }: FloatStatus): string | null =>
  shortcuts.find((shortcut) => shortcut.action === action)?.label ?? null;

export const recordingText = ({ phase, elapsedS }: FloatRecording): string =>
  phase === "paused" ? "Paused" : clock(elapsedS * 1000);
