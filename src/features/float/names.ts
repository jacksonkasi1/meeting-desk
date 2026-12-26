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
    case "paste_last":
      return "Paste Last Dictation";
    case "rewrite":
      return "Change Selected Text";
    case "improve":
      return "Improve Selected Text";
  }
}

const KEY: Record<string, string> = { "⌃": "Ctrl", "⌥": "Opt", "⇧": "Shift", "⌘": "Cmd" };

/** In words, which are easier to read than the signs: ⌥ Opt, Opt+M. */
export function keysInWords(label: string): string {
  const signs = label.match(/^[⌃⌥⇧⌘]+/)?.[0] ?? "";
  const key = label.slice(signs.length);
  if (!key && KEY[signs]) return `${signs} ${KEY[signs]}`;
  // More than two would be wider than the window.
  if (!key || signs.length === 0 || signs.length > 2) return label;
  return [...signs].map((sign) => KEY[sign]).concat(key).join("+");
}

/** Only a shortcut that works now. */
export const shortcutOf = (action: FloatAction, { shortcuts }: FloatStatus): string | null => {
  const label = shortcuts.find((shortcut) => shortcut.action === action)?.label;
  return label ? keysInWords(label) : null;
};

export const recordingText = ({ phase, elapsedS }: FloatRecording): string =>
  phase === "paused" ? "Paused" : clock(elapsedS * 1000);
