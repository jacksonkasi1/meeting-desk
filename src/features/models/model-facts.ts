import { bytes, memory } from "@/lib/format";
import { languageName, languageNames, QUICK_LANGUAGES } from "@/lib/languages";
import type { ModelDescriptor, ModelInfo } from "@/types";

export const isSpeech = ({ descriptor }: ModelInfo) => descriptor.purpose === "speech_to_text";
export const isSummary = ({ descriptor }: ModelInfo) => descriptor.purpose === "summary";
export const isSpeakers = ({ descriptor }: ModelInfo) => descriptor.purpose === "speaker_diarization";
export const isSearch = ({ descriptor }: ModelInfo) => descriptor.purpose === "search";

export const modelBytes = ({ files }: ModelDescriptor): number =>
  files.reduce((total, file) => total + file.bytes, 0);

export function supports({ languages }: ModelDescriptor, code: string): boolean {
  return languages.includes("multilingual") || languages.includes(code);
}

export interface Rating {
  id: string;
  label: string;
  /** 1 to 3, or null when there is nothing to show as a bar. */
  level: 1 | 2 | 3 | null;
  word: string;
}

/** One per usual language, because one average hides a weak language. */
export function languageRatings(model: ModelDescriptor): Rating[] {
  return QUICK_LANGUAGES.map((id) => {
    const label = languageName(id);
    const right = model.accuracy[id];
    if (!supports(model, id)) return { id, label, level: null, word: "not supported" };
    if (right === undefined) return { id, label, level: null, word: "not tested" };
    if (right >= 90) return { id, label, level: 3, word: "great" };
    if (right >= 80) return { id, label, level: 2, word: "good" };
    return { id, label, level: 1, word: "basic" };
  });
}

export function speedRating({ speed }: ModelDescriptor): Rating | null {
  const shared = { id: "speed", label: "Speed" };
  if (speed === null) return null;
  if (speed >= 80) return { ...shared, level: 3, word: "very fast" };
  if (speed >= 50) return { ...shared, level: 2, word: "fast" };
  return { ...shared, level: 1, word: "slower" };
}

/** The score is 44 x log10(times real time); see docs/model-management.md. */
export function speedSentence(speed: number): string {
  const minutes = Math.round(60 / 10 ** (speed / 44));
  const time = minutes <= 1 ? "a minute or two" : `about ${minutes} minutes`;
  return `Writing down an hour of speech takes ${time}. Telling speakers apart comes on top. Your Mac may differ.`;
}

export function accuracySentence(model: ModelDescriptor): string {
  const measured = QUICK_LANGUAGES.filter((code) => supports(model, code) && model.accuracy[code]);
  if (measured.length === 0) return "Not tested";
  const scores = measured.map((code) => `${languageName(code)} ${model.accuracy[code]}`);
  return `${scores.join(", ")}. Words right out of 100, in published tests.`;
}

/** Every language by name, the usual ones first. */
export function languageSentence({ languages }: ModelDescriptor): string {
  if (languages.includes("multilingual")) return "About 100, including English, Hindi and Tamil";
  if (languages.length === 0) return "Not known";
  const usual = QUICK_LANGUAGES.filter((code) => languages.includes(code));
  const others = languages.filter((code) => !usual.includes(code)).map(languageName);
  const names = [...usual.map(languageName), ...others.sort()];
  return names.length === 1 ? `${names[0]} only` : languageNames(names);
}

/** Short icon-row label so models stay scannable without repeating sentences. */
export function compactLanguages({ languages }: ModelDescriptor): string {
  if (languages.includes("multilingual")) return "100+ languages";
  if (languages.length === 0) return "Unknown";
  if (languages.length <= 3) return languages.map((code) => code.toUpperCase()).join(" · ");
  const hasEn = languages.includes("en");
  const extras = languages.filter((code) => code !== "en");
  if (hasEn && extras.every((code) => !["hi", "ta"].includes(code))) {
    return `EN + ${extras.length} European`;
  }
  return `${languages.slice(0, 2).map((code) => code.toUpperCase()).join(" · ")} + ${languages.length - 2}`;
}

/** Compact tested accuracy scores, e.g. "EN 97% · HI 86% · TA 78%". */
export function compactAccuracy(model: ModelDescriptor): string | null {
  const parts = QUICK_LANGUAGES.filter((code) => supports(model, code) && model.accuracy[code] !== undefined)
    .map((code) => `${code.toUpperCase()} ${model.accuracy[code]}%`);
  return parts.length > 0 ? parts.join(" · ") : null;
}

export type Fit = "well" | "tight" | "no";

/** The backend recommends a model only below a third of the memory. */
export function fit({ memoryBytes }: ModelDescriptor, macBytes: number): Fit {
  if (memoryBytes * 3 < macBytes) return "well";
  return memoryBytes < macBytes * 0.8 ? "tight" : "no";
}

export const FIT_LABEL: Record<Fit, string> = {
  well: "Runs well on this Mac",
  tight: "Runs on this Mac, but may slow other apps",
  no: "Needs more memory than this Mac has",
};

export function memorySentence(model: ModelDescriptor, macBytes: number | undefined): string {
  const needed = memory(model.memoryBytes);
  if (!macBytes) return needed;
  return `${FIT_LABEL[fit(model, macBytes)]}. Uses up to ${needed} of its ${memory(macBytes)} memory.`;
}

export function summaryOf({ descriptor, unverified }: ModelInfo): string {
  return descriptor.summary || (unverified ? "A model you added from a file on this Mac." : "");
}

/** Another model on this Mac that does the same work. */
export function replacementFor(model: ModelInfo, models: ModelInfo[]): ModelInfo | undefined {
  return models.find(
    ({ descriptor, status }) =>
      descriptor.id !== model.descriptor.id &&
      descriptor.purpose === model.descriptor.purpose &&
      status.kind === "installed",
  );
}

/** What removing it means, before the user agrees. */
export function removalSentence(model: ModelInfo, replacement?: ModelInfo): string {
  const again = model.unverified
    ? "To use it again, you need the original file."
    : "You can download it again later.";
  return [`This frees ${bytes(model.diskBytes)}.`, again, afterwards(model, replacement)]
    .filter(Boolean)
    .join(" ");
}

function afterwards(model: ModelInfo, replacement?: ModelInfo): string {
  if (!isInUse(model)) return "";
  if (replacement) return `Meeting Desk will use ${replacement.descriptor.name} instead.`;
  if (isSummary(model)) {
    return "It is the one in use, so meetings won't be summarised until you choose another.";
  }
  if (isSearch(model)) {
    return "It is the one in use, so search will find only the words you type, not their meaning.";
  }
  return isSpeech(model)
    ? "It is the one in use, so meetings can be recorded but not written down until you choose another."
    : "It is the one in use, so new transcripts won't tell speakers apart.";
}

/** Its files are on this Mac. An imported model stays listed if it fails. */
export function isPresent({ status, unverified }: ModelInfo): boolean {
  if (status.kind === "failed") return unverified;
  return status.kind === "installed" || status.kind === "verifying";
}

export const isInUse = (model: ModelInfo) =>
  model.active && model.status.kind !== "failed" && isPresent(model);

export interface ModelGroup {
  title: string;
  models: ModelInfo[];
}

export interface ModelsOverview {
  /** The model in use or, if there is none, the one to start with. */
  main: ModelInfo | undefined;
  groups: ModelGroup[];
}

const INDIAN_LANGUAGES = QUICK_LANGUAGES.filter((code) => code !== "en");
const known = ({ descriptor }: ModelInfo) =>
  INDIAN_LANGUAGES.filter((code) => supports(descriptor, code)).length;

/** Speech models: the main one, those on this Mac, then the rest by language. */
export function arrangeSpeechModels(
  models: ModelInfo[],
  recommended: (model: ModelInfo) => boolean,
  macBytes = Infinity,
): ModelsOverview {
  const rank = (model: ModelInfo) =>
    recommended(model) ? 0 : 1 + ["well", "tight", "no"].indexOf(fit(model.descriptor, macBytes));
  // Ties keep the order of the catalogue.
  const speech = models.filter(isSpeech).sort((a, b) => rank(a) - rank(b));
  const byLanguage = [...speech].sort((a, b) => known(b) - known(a));
  const main =
    speech.find(isInUse) ??
    speech.find(recommended) ??
    byLanguage.find((model) => fit(model.descriptor, macBytes) === "well");

  const others = speech.filter((model) => model !== main);
  const missing = others.filter((model) => !isPresent(model));
  const groups = [
    { title: "Installed", models: others.filter(isPresent) },
    { title: "Available", models: missing },
  ];
  return { main, groups: groups.filter((group) => group.models.length > 0) };
}

/** In use, on this Mac, recommended, then the rest as listed. */
export function arrangeByUse(models: ModelInfo[]): ModelInfo[] {
  const rank = (model: ModelInfo) => {
    if (isInUse(model)) return 0;
    if (isPresent(model)) return 1;
    return model.descriptor.recommended ? 2 : 3;
  };
  return [...models].sort((a, b) => rank(a) - rank(b));
}

export interface SummaryModels {
  models: ModelInfo[];
  /** The best of the models we recommend that runs well on this Mac. */
  recommended: ModelInfo | undefined;
}

/** Models that write summaries: in use, on this Mac, recommended, then by fit. */
export function arrangeSummaryModels(models: ModelInfo[], macBytes = Infinity): SummaryModels {
  const summary = models.filter(isSummary);
  const recommended = summary
    .filter((m) => m.descriptor.recommended && fit(m.descriptor, macBytes) === "well")
    .sort((a, b) => b.descriptor.memoryBytes - a.descriptor.memoryBytes)[0];
  const rank = (model: ModelInfo) => {
    if (isInUse(model)) return 0;
    if (isPresent(model)) return 1;
    if (model === recommended) return 2;
    return 3 + ["well", "tight", "no"].indexOf(fit(model.descriptor, macBytes));
  };
  // Ties keep the order of the catalogue.
  return { models: summary.sort((a, b) => rank(a) - rank(b)), recommended };
}
