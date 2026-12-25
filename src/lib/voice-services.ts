import type { VoiceService } from "@/types";

interface VoiceServiceFacts {
  name: string;
  /** Who receives the sound. */
  company: string;
  /** Used with a key of the person's own, which is billed. */
  needsKey: boolean;
}

export const VOICE_SERVICES: Record<VoiceService, VoiceServiceFacts> = {
  codex: { name: "Codex", company: "OpenAI", needsKey: false },
  deepgram: { name: "Deepgram", company: "Deepgram", needsKey: true },
  openai: { name: "OpenAI", company: "OpenAI", needsKey: true },
};

/** Codex hears live speech only, so this Mac writes the finished transcript. */
export const writesTranscripts = (service: VoiceService) => VOICE_SERVICES[service].needsKey;
