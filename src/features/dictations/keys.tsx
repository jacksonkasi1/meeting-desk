import { Keycaps } from "@/components/ui/keycaps";
import { labelKeys, shortcutKeys } from "@/features/settings/shortcut";
import type { Shortcut, ShortcutInfo } from "@/types";

/** The keys that work now, which may be others until typing is allowed. Null if none do. */
export function keysNow(chosen: Shortcut | null, info: ShortcutInfo | undefined): string[] | null {
  if (!chosen || !info?.label) return null;
  return info.problem ? labelKeys(info.label) : shortcutKeys(chosen, info.label);
}

/** Keys inside a sentence, also for whoever hears the page. */
export function Keys({ keys }: { keys: string[] }) {
  return (
    <span className="inline-flex items-center align-middle">
      <Keycaps keys={keys} />
      <span className="sr-only">{keys.join(" ")}</span>
    </span>
  );
}
