import { readFileSync } from "node:fs";
import { expect, it } from "vitest";
import {
  accuracySentence,
  arrangeSpeechModels,
  arrangeSummaryModels,
  fit,
  languageRatings,
  languageSentence,
  speedRating,
  speedSentence,
} from "@/features/models/model-facts";
import type { ModelDescriptor, ModelInfo } from "@/types";

const GIB = 1024 ** 3;

/** The real catalogue, so that a change there is noticed here. */
const catalogue = (JSON.parse(readFileSync("crates/inference/catalogue.json", "utf8")) as Partial<ModelDescriptor>[]).map(
  (entry): ModelInfo => ({
    descriptor: { bundled: false, recommended: false, speed: null, accuracy: {}, live: false, ...entry } as ModelDescriptor,
    status: { kind: "notInstalled" },
    active: false,
    loaded: false,
    unverified: false,
    diskBytes: 0,
  }),
);
const modelOf = (id: string, change: Partial<ModelInfo> = {}): ModelInfo => {
  const model = catalogue.find((m) => m.descriptor.id === id);
  if (!model) throw new Error(`The catalogue has no ${id}`);
  return { ...model, ...change };
};
const installed = { kind: "installed" } as const;
const words = (id: string) => languageRatings(modelOf(id).descriptor).map((r) => r.word);
const large = ({ descriptor }: ModelInfo) => descriptor.id === "whisper-large-v3";
const none = () => false;

it("rates each usual language on its own", () => {
  expect(words("whisper-large-v3")).toEqual(["great", "good", "good"]);
  expect(words("whisper-large-v3-turbo")).toEqual(["great", "good", "basic"]);
  expect(words("cohere-transcribe-2.0")).toEqual(["great", "not supported", "not supported"]);
});

it("does not rate what was not tested", () => {
  const model = { ...modelOf("whisper-large-v3").descriptor, languages: ["multilingual"], accuracy: { en: 96 }, speed: null };
  expect(languageRatings(model).map((r) => r.word)).toEqual(["great", "not tested", "not tested"]);
  expect(languageRatings(model)[1]?.level).toBeNull();
  expect(speedRating(model)).toBeNull();
  expect(accuracySentence({ ...model, accuracy: {} })).toBe("Not tested");
});

it("turns the speed score back into minutes", () => {
  expect(speedSentence(34)).toContain("about 10 minutes");
  expect(speedSentence(53)).toContain("about 4 minutes");
  expect(speedSentence(100)).toContain("a minute or two");
});

it("lists languages with the usual ones first", () => {
  expect(languageSentence(modelOf("parakeet-unified-en-0.6b").descriptor)).toBe("English only");
  expect(languageSentence(modelOf("nemotron-3.5-asr-streaming-0.6b").descriptor)).toMatch(/^English, Hindi, Arabic, /);
  expect(languageSentence({ ...modelOf("whisper-small").descriptor, languages: [] })).toBe("Not known");
});

it("judges memory against this Mac", () => {
  const { descriptor } = modelOf("whisper-large-v3");
  expect([36, 8, 4].map((size) => fit(descriptor, size * GIB))).toEqual(["well", "tight", "no"]);
});

it("groups available models together, leaving none out", () => {
  const { main, groups } = arrangeSpeechModels(catalogue, large, 36 * GIB);
  expect(main?.descriptor.id).toBe("whisper-large-v3");
  expect(groups.map((g) => [g.title, g.models.length])).toEqual([["Available", 13]]);
  const speech = catalogue.filter((m) => m.descriptor.purpose === "speech_to_text");
  expect(groups.flatMap((g) => g.models).length + 1).toBe(speech.length);
});

it("puts the model in use first, then the others on this Mac", () => {
  const turbo = modelOf("whisper-large-v3-turbo", { status: installed, active: true });
  const small = modelOf("whisper-small", { status: installed });
  const { main, groups } = arrangeSpeechModels([modelOf("whisper-large-v3"), small, turbo], large, 36 * GIB);
  expect(main).toBe(turbo);
  expect(groups[0]).toEqual({ title: "Installed", models: [small] });
});

it("does not call a chosen model that is not installed in use", () => {
  const chosen = modelOf("whisper-small", { active: true });
  const { main } = arrangeSpeechModels([chosen, modelOf("whisper-large-v3")], large, 36 * GIB);
  expect(main?.descriptor.id).toBe("whisper-large-v3");
});

it("offers one that fits when the backend recommends none", () => {
  const { main } = arrangeSpeechModels(catalogue, none, 8 * GIB);
  expect(main?.descriptor.id).toBe("whisper-large-v3-turbo");
});

const writer = (id: string, gib: number, recommended: boolean): ModelInfo => ({
  ...modelOf("whisper-small"),
  descriptor: { ...modelOf("whisper-small").descriptor, id, purpose: "summary", memoryBytes: gib * GIB, recommended },
});

it("recommends for summaries only what runs well on this Mac", () => {
  const all = [writer("large", 20, true), writer("medium", 10, true), writer("small", 2, true), writer("other", 1, false)];
  const best = (macGib: number) => arrangeSummaryModels(all, macGib * GIB).recommended?.descriptor.id;
  expect([128, 36, 8, 4].map(best)).toEqual(["large", "medium", "small", undefined]);
  expect(arrangeSummaryModels(all, 36 * GIB).models.map((m) => m.descriptor.id)).toEqual(["medium", "small", "other", "large"]);
});
