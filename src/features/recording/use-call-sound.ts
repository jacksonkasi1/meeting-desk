import { isComputer, withComputer } from "@/lib/sources";
import { askFor } from "@/services/access";
import { useSettings } from "@/stores/settings";
import { attempt } from "@/stores/toasts";
import type { RecordingStatus } from "@/types";

type Sources = Pick<RecordingStatus, "sources">;
import { useComputerPermission } from "./use-computer-permission";
import type { RecordingChanges } from "./use-recording-changes";

/** True when the other people should be recorded but are not. */
export const useCallSoundMissing = ({ sources }: Sources): boolean =>
  useSettings((s) => !!s.settings?.computerSound) && !sources.some(isComputer);

/** Whether the running recording has the other people on a call, and changing it. */
export function useCallSound(status: Sources, { editSources }: RecordingChanges) {
  const recorded = status.sources.some(isComputer);
  const missing = useCallSoundMissing(status);
  const { permission, refresh } = useComputerPermission(missing);
  // Only a change is saved: the small window may add the call, and may not write settings.
  const save = async (computerSound: boolean) => {
    const { settings, update } = useSettings.getState();
    if (settings?.computerSound !== computerSound) await update({ computerSound });
  };

  const turnOn = async () => {
    const answer = await attempt(() => askFor("computer"));
    if (answer === "granted") await editSources((sources) => withComputer(sources, true));
    // Saved last, so that nothing is reported missing while it is being added.
    await Promise.all([save(true), refresh()]);
  };
  const turnOff = async () => {
    await save(false);
    if (recorded) await editSources((sources) => withComputer(sources, false));
  };

  return { on: recorded || missing, missing, permission, turnOn, turnOff };
}
