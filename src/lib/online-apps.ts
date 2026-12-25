import type { OnlineApp, OnlineAppInfo, OnlineModel } from "@/types";

interface OnlineAppFacts {
  name: string;
  /** What a person gets. */
  gives: string;
  /** What has to be installed, and signed in to. */
  comesWith: string;
  /** Who receives what is asked. */
  company: string;
  /** Whether it can be given the pictures in the notes. */
  seesPictures: boolean;
  /** What else to know before anything is sent. */
  terms: string;
}

export const ONLINE_APPS: Record<OnlineApp, OnlineAppFacts> = {
  codex: {
    name: "Codex",
    gives: "Answers with your ChatGPT plan.",
    comesWith: "the ChatGPT app",
    company: "OpenAI",
    seesPictures: true,
    terms: "It uses your ChatGPT plan's allowance.",
  },
  antigravity: {
    name: "Antigravity",
    gives: "Answers with your Google account.",
    comesWith: "Antigravity",
    company: "Google",
    seesPictures: false,
    terms:
      "Google may use this text to improve its products, and people at Google may read it. You can change this in Antigravity's settings.",
  },
};

export const ONLINE_APP_IDS = Object.keys(ONLINE_APPS) as OnlineApp[];

/** The models to offer. The chosen one is there even before the app has answered. */
export function modelsOf(app: OnlineApp, info: OnlineAppInfo | undefined, chosen: OnlineModel | null): OnlineModel[] {
  const models = info?.models ?? [];
  if (chosen?.app !== app || models.some(({ id }) => id === chosen.id)) return models;
  return [chosen, ...models];
}
