import { useId } from "react";
import { Button } from "@/components/ui/button";
import { Row, RowGroup } from "@/components/ui/rows";
import { useAction } from "@/hooks/use-action";
import { bytes } from "@/lib/format";
import { api } from "@/services/api";
import type { LocalModel, LocalModels as Found, ModelPurpose, NotUsed, OtherModel } from "@/types";
import { onlyThereSentence } from "./use-local-models";

/** What a model does, when it is not the usual thing. */
const PURPOSE: Partial<Record<ModelPurpose, string>> = {
  speaker_diarization: "Tells speakers apart",
  summary: "Writes summaries",
};

/** Why a model is shown without a button. */
const NOT_USED: Record<NotUsed, string> = {
  format: "Its file opens only in that app",
  search: "Only for searching, which Meeting Desk does without a model",
  voices: "Tells speakers apart, but isn’t tested with Meeting Desk",
};

/** Models other apps downloaded, ready to use here without a download. */
export function LocalModels({ found }: { found: Found | null }) {
  if (!found || found.models.length + found.others.length === 0) return null;
  return (
    <RowGroup title="Already on this Mac">
      {found.models.map((model) => (
        <LocalModelRow key={model.id} model={model} />
      ))}
      {found.others.map((model) => (
        <OtherModelRow key={`${model.app} ${model.name}`} model={model} />
      ))}
      {found.unusableFrom.length > 0 && (
        <p className="py-3 text-label text-muted">{onlyThereSentence(found.unusableFrom)}</p>
      )}
    </RowGroup>
  );
}

function OtherModelRow({ model }: { model: OtherModel }) {
  return (
    <Row
      title={model.name}
      description={`${NOT_USED[model.reason]} · Downloaded by ${model.app} · ${bytes(model.bytes)}`}
    >
      <span className="text-label text-muted">Not used here</span>
    </Row>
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
