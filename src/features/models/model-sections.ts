import type { ModelInfo, ModelPurpose } from "@/types";

export type ModelSection = "speech" | "speakers" | "summaries";

const SECTIONS: { id: ModelSection; label: string; purpose: ModelPurpose }[] = [
  { id: "speech", label: "Speech", purpose: "speech_to_text" },
  { id: "speakers", label: "Speakers", purpose: "speaker_diarization" },
  { id: "summaries", label: "Summaries and Assistant", purpose: "summary" },
];

/** The kinds of models there are, in the order of the screen. */
export const modelSections = (models: ModelInfo[]) =>
  SECTIONS.filter(({ purpose }) => models.some((m) => m.descriptor.purpose === purpose));
