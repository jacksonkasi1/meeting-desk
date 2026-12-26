import { askFor } from "@/services/access";
import { useSettings } from "@/stores/settings";
import { attempt } from "@/stores/toasts";

/**
 * Shows the events of the Calendar of this Mac beside the meetings from now
 * on, and lets macOS ask whether it may be read. Settings and the calendar
 * itself both offer this; nothing is read before a person chose it.
 */
export async function showMacCalendar(): Promise<void> {
  if (await useSettings.getState().update({ macCalendar: true })) await attempt(() => askFor("calendar"));
}

export const useMacCalendar = (): boolean => useSettings((s) => s.settings?.macCalendar ?? false);
