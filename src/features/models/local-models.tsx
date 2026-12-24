import { useId } from "react";
import { Button } from "@/components/ui/button";
import { Row, RowGroup } from "@/components/ui/rows";
import { useAction } from "@/hooks/use-action";
import { bytes } from "@/lib/format";
import { api } from "@/services/api";
import type { LocalModel, LocalModels as Found, ModelPurpose } from "@/types";
import { onlyThereSentence } from "./use-local-models";

/** What a model does, when it is not the usual thing. */
const PURPOSE: Partial<Record<ModelPurpose, string>> = {
  speaker_diarization: "Tells speakers apart",
  summary: "Writes summaries",
};

/** Models other apps downloaded, ready to use here without a download. */
export function LocalModels({ found }: { found: Found | null }) {
  if (!found || found.models.length === 0) return null;
  return (
    <RowGroup title="Already on this Mac">
      {found.models.map((model) => (
        <LocalModelRow key={model.id} model={model} />
      ))}
      {found.unusableFrom.length > 0 && (
        <p className="py-3 text-label text-muted">{onlyThereSentence(found.unusableFrom)}</p>
      )}
    </RowGroup>
  );
}

function LocalModelRow({ model }: { model: LocalModel }) {
  const { busy, run } = useAction();
  const nameId = useId();
  return (
    <Row
      title={<span id={nameId}>{model.name}</span>}
      description={[PURPOSE[model.purpose], `Downloaded by ${model.app}`, bytes(model.bytes)]
        .filter(Boolean)
        .join(" · ")}
    >
      <Button
        size="sm"
        disabled={busy}
        aria-describedby={nameId}
        onClick={() => void run(() => api.useLocalModel(model.id), `${model.name} is in use`)}
      >
        {busy ? "Getting ready…" : "Use Model"}
      </Button>
    </Row>
  );
}
