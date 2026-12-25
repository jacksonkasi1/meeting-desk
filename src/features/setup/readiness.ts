import { isInUse } from "@/features/models/model-facts";
import { takesFiles, VOICE_SERVICES } from "@/lib/voice-services";
import type { ModelInfo, ModelPurpose, OnlineSettings } from "@/types";

/** How far one thing is: it works, it is on its way, or nobody chose yet. */
export interface Readiness {
  state: "ready" | "coming" | "missing";
  /** Who does it, or what is still to do. */
  text: string;
  /** It is downloaded, and one press makes it the one in use. */
  unused?: boolean;
}

const busy = ({ status }: ModelInfo) => status.kind === "downloading" || status.kind === "verifying";
const there = ({ status }: ModelInfo) => status.kind === "installed";

/** The model of this Mac for one kind of work. */
function local(models: ModelInfo[], purpose: ModelPurpose, optional: boolean): Readiness {
  const mine = models.filter((model) => model.descriptor.purpose === purpose);
  const used = mine.find(isInUse);
  if (used) return { state: "ready", text: `${used.descriptor.name}, on this Mac` };
  const coming = mine.find(busy);
  if (coming) return { state: "coming", text: `${coming.descriptor.name} is downloading` };
  const waiting = mine.find(there);
  if (waiting) return { state: "missing", text: `${waiting.descriptor.name} is downloaded. Press Use Model.`, unused: true };
  return { state: "missing", text: optional ? "Not chosen. You can add it later." : "Nothing chosen yet" };
}

/** Who writes down what is said. */
export function wordsReadiness(models: ModelInfo[], online: OnlineSettings): Readiness {
  const here = local(models, "speech_to_text", false);
  if (!online.voice) return here;
  const { name } = VOICE_SERVICES[online.voice];
  if (takesFiles(online.voice) || here.state === "ready") return { state: "ready", text: `${name}, online` };
  // It hears only what is spoken now.
  return { state: "ready", text: `${name}, online. Files you add need a speech model on this Mac.` };
}

/** Who answers in the Assistant and writes the summaries. */
export function assistantReadiness(models: ModelInfo[], online: OnlineSettings): Readiness {
  if (online.assistant) return { state: "ready", text: `${online.assistant.name}, online` };
  return local(models, "summary", true);
}

/** A step is done with what works, and with what is on its way. */
export const isSettled = ({ state }: Readiness) => state !== "missing";
