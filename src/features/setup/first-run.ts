import { useEffect } from "react";
import { api } from "@/services/api";
import { useModels } from "@/stores/models";
import { useSettings } from "@/stores/settings";
import { type SetupStep, useSetup } from "@/stores/setup";
import type { MeetingQuery, ModelInfo, Settings } from "@/types";

const ANY: MeetingQuery = { text: null, statuses: [], fromMs: null, toMs: null, folderId: null };

/** A model a person put on this Mac. The ones that come with the app say nothing. */
const added = ({ descriptor, status }: ModelInfo) => !descriptor.bundled && status.kind !== "notInstalled";

const connected = ({ online }: Settings) => online.connected.length > 0 || online.voice !== null;

/** Somebody with a model or a connection has set the app up already. */
export const usesItAlready = (settings: Settings, models: ModelInfo[]) => connected(settings) || models.some(added);

/**
 * Decides once whether the setup is for this person. After an update nothing
 * is remembered yet, so whoever has a model, a connection or a meeting is left alone.
 */
async function decide(settings: Settings, models: ModelInfo[] | null): Promise<void> {
  const { known, show, leaveAlone, leaveOpen } = useSetup.getState();
  if (known) return;
  // Without the models nobody can tell, and nobody is put through it by mistake.
  if (!models) return leaveOpen();
  if (usesItAlready(settings, models)) return leaveAlone();
  try {
    const meetings = await api.listMeetings(ANY);
    if (useSetup.getState().known) return;
    if (meetings.length > 0) leaveAlone();
    else show("welcome");
  } catch {
    leaveOpen();
  }
}

/** The step to show, null for the app itself, or undefined while that is not known. */
export function useFirstRun(): SetupStep | null | undefined {
  const settings = useSettings((s) => s.settings);
  const models = useModels((s) => s.models);
  const failed = useModels((s) => s.error !== null);
  const known = useSetup((s) => s.known);
  const step = useSetup((s) => s.step);
  useEffect(() => {
    if (!known && settings && (models || failed)) void decide(settings, models);
  }, [known, settings, models, failed]);
  return known ? step : undefined;
}
