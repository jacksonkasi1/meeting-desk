import { create } from "zustand";
import { api, on } from "@/services/api";

/** Whether the window fills the screen. The buttons of the window are away then, and their room is free. */
export const useFullScreen = create<boolean>(() => false);

const set = (full: boolean) => useFullScreen.setState(full, true);

/** Keeps it current. Returns a cleanup function. */
export function followFullScreen(): () => void {
  // Without an answer the window is taken for an ordinary one.
  void api.windowFullScreen().then(set, () => undefined);
  return on("window-full-screen", set);
}
