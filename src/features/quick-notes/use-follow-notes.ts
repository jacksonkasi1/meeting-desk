import { useEffect } from "react";
import { followQuickNotes } from "@/stores/quick-notes";

/** Keeps the list and the titles of the tabs current. */
export const useFollowNotes = (): void => useEffect(followQuickNotes, []);
