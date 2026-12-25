import { useShortcutsInfo } from "@/features/settings/use-shortcuts-info";
import { useAccess } from "@/hooks/use-access";

/** What macOS allows now. Reading it never asks the person. */
export function usePermissions() {
  const microphone = useAccess("microphone");
  const computer = useAccess("computer");
  const { access: typing, allowTyping } = useShortcutsInfo();
  const done = microphone.permission === "granted" && computer.permission === "granted" && typing?.allowed === true;
  return { microphone, computer, typing, allowTyping, done };
}
