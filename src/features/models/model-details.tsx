import { Disclosure } from "@/components/ui/disclosure";
import { bytes } from "@/lib/format";
import { useSettings } from "@/stores/settings";
import type { ModelInfo } from "@/types";
import { FactList } from "./fact-list";
import {
  accuracySentence,
  isSearch,
  isSpeech,
  languageSentence,
  memorySentence,
  modelBytes,
  speedSentence,
  summaryOf,
} from "./model-facts";
import { ModelUpkeep } from "./model-upkeep";

/** Everything else about a model, shown when its row is expanded. */
export function ModelDetails({ model }: { model: ModelInfo }) {
  const { descriptor, status, unverified } = model;
  const macBytes = useSettings((s) => s.info?.memoryBytes);
  const speech = isSpeech(model);
  const summary = summaryOf(model);
  return (
    <div className="mt-3 space-y-3 border-t border-line pt-3 pl-12">
      {summary && <p className="text-label text-muted">{summary}</p>}
      <FactList
        facts={{
          Languages: (speech || isSearch(model)) && languageSentence(descriptor),
          Accuracy: speech && accuracySentence(descriptor),
          Speed: speech && descriptor.speed !== null && speedSentence(descriptor.speed),
          "While you record":
            speech && (descriptor.live ? "Words appear right away" : "Words appear a few seconds behind"),
          Memory: memorySentence(descriptor, macBytes),
          "Space on disk": bytes(modelBytes(descriptor)),
          "Made by": descriptor.maker,
        }}
      />
      <div className="flex flex-wrap items-start justify-between gap-3 pt-1">
        <Disclosure label="Technical details" panelClassName="bg-canvas">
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
    </div>
  );
}
