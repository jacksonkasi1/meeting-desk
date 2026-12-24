import { useCallback, useEffect, useState } from "react";
import { onFloat, shortcuts } from "@/services/float";
import { attempt } from "@/stores/toasts";
import type { AccessibilityState, FloatAction, Shortcut, ShortcutInfo } from "@/types";

/** What macOS allows and which shortcuts work, looked at again whenever a person comes back. */
export function useShortcutsInfo() {
  const [list, setList] = useState<ShortcutInfo[]>([]);
  const [access, setAccess] = useState<AccessibilityState | null>(null);
  const load = useCallback(() => {
    // Without an answer the settings still show what was chosen.
    shortcuts.list().then(setList, () => undefined);
    shortcuts.accessibility().then(setAccess, () => undefined);
  }, []);
  useEffect(() => {
    load();
    const stop = onFloat("shortcuts-changed", load);
    window.addEventListener("focus", load);
    return () => {
      stop();
      window.removeEventListener("focus", load);
    };
  }, [load]);

  const choose = (action: FloatAction, shortcut: Shortcut | null) =>
    attempt(async () => {
      await shortcuts.set(action, shortcut);
      load();
    });
  const allowTyping = () =>
    attempt(async () => {
      await shortcuts.requestAccessibility();
      load();
    });
  const infoOf = (action: FloatAction) => list.find((info) => info.action === action);
  return { infoOf, access, choose, allowTyping };
}
