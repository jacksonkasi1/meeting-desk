import type { NotTyped } from "@/types";

/** One line: why the words are on a card and not in the text, or what to do. */
export const WHY: Record<NotTyped, string> = {
  no_permission: "Press ⌘V where you want it.",
  update_took_permission: "After an update macOS asks again. Press Type It for Me, then switch Meeting Desk on.",
  moved_away: "You had moved to another window.",
  password_field: "This is a password field, so nothing was typed or copied.",
  no_text_field: "The cursor was not in a text.",
  interrupted: "Another window came to the front. A part may be there already.",
  locked: "Your Mac was locked.",
  escaped: "You pressed Esc, so nothing was typed.",
};
