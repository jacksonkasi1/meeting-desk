import { pathOf } from "@/app/route-path";
import { finishDictation } from "@/features/dictation/here";
import { coalesce } from "@/lib/coalesce";
import { on } from "@/services/api";
import { windows } from "@/services/windows";
import { useModels } from "@/stores/models";
import { type Navigator, setNavigator } from "@/stores/nav";
import { followClaims, leaveNotes, returnToNotes } from "@/stores/notes";
import { useSettings } from "@/stores/settings";
import { attempt } from "@/stores/toasts";

export interface SmallWindowLife {
  /** The window is shown, for the first time or again. */
  onOpen: () => void;
  /** It is hidden. Its page stays for some minutes. */
  onClose?: () => void;
  /** Whether this window shows a route itself. All others open in the main window. */
  showsHere?: (route: Parameters<Navigator>[0]) => boolean;
}

/** What each small window needs of the app. Returns a cleanup function. */
export function connectSmall({ onOpen, onClose, showsHere }: SmallWindowLife): () => void {
  const models = coalesce(useModels.getState().load);
  const settings = coalesce(useSettings.getState().load);
  setNavigator((route) => {
    if (showsHere?.(route)) return false;
    void attempt(() => windows.openMain(pathOf(route)));
    return true;
  });
  const subscriptions = [
    on("models-changed", () => void models()),
    on("settings-changed", () => void settings()),
    followClaims(),
    on("window-opened", () => {
      void returnToNotes();
      onOpen();
    }),
    on("window-closed", () => {
      // The microphone never stays on in a window that cannot be seen.
      finishDictation();
      void leaveNotes();
      onClose?.();
    }),
  ];
  void settings();
  void models();
  void returnToNotes();
  // Rust says so too, but often before this page listens.
  onOpen();
  return () => {
    subscriptions.forEach((unsubscribe) => unsubscribe());
    setNavigator(null);
  };
}
