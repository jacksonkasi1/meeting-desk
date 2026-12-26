import type { FloatAction, FloatingSettings, Shortcut } from "@/types";
import { sameShortcut } from "./shortcut";

/** Every shortcut of the floating control, with what a person calls it. */
export const shortcutUses = (floating: FloatingSettings): [FloatAction, string, Shortcut | null][] => [
  ["dictate", "Dictate", floating.dictate],
  ["notetaker", "Notetaker", floating.notetaker],
  ["quick_notes", "Quick Notes", floating.quickNotes],
  ["paste_last", "Paste Last Dictation", floating.pasteLast],
  ["rewrite", "Change Selected Text", floating.rewrite],
  ["improve", "Improve Selected Text", floating.improve],
];

/** Why a shortcut cannot be had for `action`: something else has it. */
export const refuseTaken = (floating: FloatingSettings, action: FloatAction) => (shortcut: Shortcut) => {
  const other = shortcutUses(floating).find(([name, , its]) => name !== action && sameShortcut(shortcut, its));
  return other ? `You use this for ${other[1]}.` : null;
};
