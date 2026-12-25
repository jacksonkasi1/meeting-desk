import { Check } from "lucide-react";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { Row, RowGroup } from "@/components/ui/rows";
import { RemoveModel } from "@/features/models/remove-model";
import { useModels } from "@/stores/models";
import { go } from "@/stores/nav";
import type { ModelInfo, ModelPurpose, StoredModel } from "@/types";
import { StorageRow } from "./storage-row";

const PURPOSE: Record<ModelPurpose, string> = {
  speech_to_text: "Writes down what is said",
  speaker_diarization: "Tells speakers apart",
  voice_activity: "Notices when someone speaks",
  summary: "Writes summaries and answers",
  search: "Finds by meaning",
};

/** What a person sees of its state, if it is not simply there. */
function noteOn(info: ModelInfo | undefined): string | null {
  switch (info?.status.kind) {
    case "downloading":
      return "Downloading";
    case "verifying":
      return "Being checked";
    case "notInstalled":
      return "Unfinished download";
    case "failed":
      return "Damaged";
    default:
      return null;
  }
}

/** Every model that takes space. More on each is under AI Models. */
export function StorageModels({ models }: { models: StoredModel[] }) {
  const known = useModels((s) => s.models);
  const [removing, setRemoving] = useState<ModelInfo | null>(null);
  return (
    <RowGroup title="AI models">
      {models.length > 0 && (
        <ul className="@container divide-y divide-line">
          {models.map((model) => {
            const info = known?.find((m) => m.descriptor.id === model.id);
            const note = noteOn(info);
            const busy = info?.status.kind === "downloading" || info?.status.kind === "verifying";
            return (
              <StorageRow
                key={model.id}
                name={model.name}
                detail={note ? `${PURPOSE[model.purpose]}. ${note}.` : PURPOSE[model.purpose]}
                size={model.bytes}
                mark={model.active && <InUse />}
              >
                <Button
                  size="sm"
                  aria-label={`Remove ${model.name}…`}
                  disabled={!info || busy}
                  onClick={() => info && setRemoving(info)}
                >
                  Remove…
                </Button>
              </StorageRow>
            );
          })}
        </ul>
      )}
      {models.length === 0 && (
        <Row title="No models on this Mac">
          <Button size="sm" onClick={() => go({ name: "models" })}>Open AI Models</Button>
        </Row>
      )}
      {removing && <RemoveModel model={removing} onClose={() => setRemoving(null)} />}
    </RowGroup>
  );
}

const InUse = () => (
  <span className="inline-flex items-center gap-1 text-label font-medium text-accent-text">
    <Check aria-hidden className="size-3.5" /> In use
  </span>
);
