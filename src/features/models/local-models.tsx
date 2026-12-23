import { useId } from "react";
import { Button } from "@/components/ui/button";
import { Row, RowGroup } from "@/components/ui/rows";
import { useAction } from "@/hooks/use-action";
import { bytes } from "@/lib/format";
import { api } from "@/services/api";
import type { LocalModel, LocalModels as Found } from "@/types";
import { onlyThereSentence } from "./use-local-models";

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
  const forSpeakers = model.purpose === "speaker_diarization";
  return (
    <Row
      title={<span id={nameId}>{model.name}</span>}
      description={[forSpeakers && "Tells speakers apart", `Downloaded by ${model.app}`, bytes(model.bytes)]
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
