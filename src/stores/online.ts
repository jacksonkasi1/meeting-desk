import { create } from "zustand";
import { VOICE_SERVICES, writesTranscripts } from "@/lib/voice-services";
import { api, toAppError } from "@/services/api";
import { useSettings } from "@/stores/settings";
import type { AppError, ModelInfo, OnlineApp, OnlineAppInfo, OnlineModel, Settings, VoiceService } from "@/types";

interface OnlineState {
  /** Null until they were asked for the first time. */
  apps: OnlineAppInfo[] | null;
  checking: boolean;
  error: AppError | null;
  /** The apps' own icons. Null until they were asked for. */
  icons: Partial<Record<OnlineApp, string>> | null;
  /** Asks the apps, which takes some seconds. What is known stays meanwhile. */
  check: () => Promise<void>;
}

export const useOnline = create<OnlineState>((set, get) => ({
  apps: null,
  checking: false,
  error: null,
  icons: null,
  check: async () => {
    if (get().checking) return;
    set({ checking: true, error: null });
    try {
      set({ apps: await api.onlineApps(), checking: false });
    } catch (cause) {
      set({ error: toAppError(cause), checking: false });
    }
  },
}));

/** Asks only if one of these is not known to be ready. */
export function checkUnlessReady(wanted: OnlineApp[]): void {
  const { apps, check } = useOnline.getState();
  const ready = (app: OnlineApp) => apps?.some((info) => info.app === app && info.state === "ready");
  if (!wanted.every(ready)) void check();
}

/** Once is enough. Without an icon a plain sign is drawn. */
export function loadIcons(): void {
  if (useOnline.getState().icons) return;
  useOnline.setState({ icons: {} });
  void api.onlineAppIcons().then((icons) => useOnline.setState({ icons }), () => undefined);
}

/** The online model that answers for the Assistant, or null for the one on this Mac. */
export const useOnlineModel = () => useSettings((s) => s.settings?.online.assistant ?? null);

const keep = (settings: Settings) => useSettings.setState({ settings });
const current = () => useSettings.getState().settings?.online;

/**
 * Only after the person has read what is sent. Its first model answers and
 * writes summaries from then on. Rejects if the app is not ready.
 */
export const connectOnline = async (app: OnlineApp) => keep(await api.connectOnlineApp(app));

export const disconnectOnline = async (app: OnlineApp) => keep(await api.disconnectOnlineApp(app));

/** With a model of another app, summaries are written on this Mac again, and it gets no pictures. */
export const answerOnline = async (model: OnlineModel) => keep(await api.chooseOnlineModel(model));

/** Goes back to this Mac, and to the model named, if any. */
export async function answerHere(model?: ModelInfo): Promise<void> {
  if (model && !model.active) await api.activateModel(model.descriptor.id);
  if (current()?.assistant) keep(await api.chooseOnlineModel(null));
}

export const setOnlineSummaries = async (on: boolean) => keep(await api.setOnlineSummaries(on));

export const setOnlinePictures = async (on: boolean) => keep(await api.setOnlinePictures(on));

/** Only after the person has read that sound is sent there. Null is this Mac. */
export const chooseVoice = async (service: VoiceService | null) => keep(await api.chooseVoiceService(service));

/** The name of the service that writes finished transcripts, or null for this Mac. */
export const useTranscriptService = () =>
  useSettings((s) => {
    const voice = s.settings?.online.voice;
    return voice && writesTranscripts(voice) ? VOICE_SERVICES[voice].name : null;
  });

/** This Mac listens again if that service was in use. */
export const removeVoiceKey = async (service: VoiceService) => keep(await api.removeVoiceKey(service));
