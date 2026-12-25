import type { ModelSection } from "@/stores/nav";
import type { LocalModel, ModelInfo, ModelPurpose } from "@/types";

export type { ModelSection };

interface Section {
  id: ModelSection;
  label: string;
  purpose: ModelPurpose;
}

const SECTIONS: Section[] = [
  { id: "speech", label: "Speech", purpose: "speech_to_text" },
  { id: "speakers", label: "Speakers", purpose: "speaker_diarization" },
  { id: "summaries", label: "Summaries and Assistant", purpose: "summary" },
  { id: "search", label: "Search", purpose: "search" },
];

/** The kinds of models there are, in the order of the tabs. */
export const modelSections = (models: ModelInfo[]) =>
  SECTIONS.filter(({ purpose }) => models.some((m) => m.descriptor.purpose === purpose));

export const sectionOf = ({ descriptor }: ModelInfo): ModelSection =>
  SECTIONS.find(({ purpose }) => purpose === descriptor.purpose)?.id ?? "speech";

/** Models of other apps that belong in this tab. */
export const foundIn = ({ purpose }: Section, found: LocalModel[]) =>
  found.filter((model) => model.purpose === purpose);
