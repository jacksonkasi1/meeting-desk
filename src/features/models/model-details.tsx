import { Disclosure } from "@/components/ui/disclosure";
import { bytes } from "@/lib/format";
import { useSettings } from "@/stores/settings";
import type { ModelInfo } from "@/types";
import { FactList } from "./fact-list";
import { ModelUpkeep } from "./model-upkeep";
import {
  accuracySentence,
  isSpeech,
  languageSentence,
  memorySentence,
  modelBytes,
  speedSentence,
} from "./model-facts";

/** Everything else about a model, shown when its row is opened. */
export function ModelDetails({ model }: { model: ModelInfo }) {
  const { descriptor, status, unverified } = model;
  const macBytes = useSettings((s) => s.info?.memoryBytes);
  const speech = isSpeech(model);
  return (
    <div className="mt-5 space-y-4">
      <FactList
        facts={{
          Languages: speech && languageSentence(descriptor),
          Accuracy: speech && accuracySentence(descriptor),
          Speed: speech && descriptor.speed !== null && speedSentence(descriptor.speed),
          "While you record":
            speech && (descriptor.live ? "Words appear right away" : "Words appear a few seconds behind"),
          Memory: memorySentence(descriptor, macBytes),
          "Space on disk": bytes(modelBytes(descriptor)),
          "Made by": descriptor.maker,
        }}
      />
      <Disclosure label="Technical details">
        <FactList
          facts={{
            Version: descriptor.version,
            Runtime: descriptor.runtime,
            Licence: descriptor.license,
            Source: unverified && "Imported, not checked by Meeting Desk",
          }}
        />
      </Disclosure>
      {status.kind === "installed" && <ModelUpkeep model={model} />}
    </div>
  );
}
