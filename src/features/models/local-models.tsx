import { useId } from "react";
import { Button } from "@/components/ui/button";
import { Row, RowGroup } from "@/components/ui/rows";
import { useAction } from "@/hooks/use-action";
import { bytes } from "@/lib/format";
import { api } from "@/services/api";
import { useModels } from "@/stores/models";
import type { LocalModel } from "@/types";
import { onlyThereSentence } from "./use-local-models";

interface LocalModelsProps {
  /** Those of one kind. */
  models: LocalModel[];
  /** Apps with other models of this kind that only they can run. */
  onlyThere?: string[];
  blocked: boolean;
}

/** Models other apps downloaded, ready to use here. */
export function LocalModels({ models, onlyThere = [], blocked }: LocalModelsProps) {
  if (models.length === 0) return null;
  return (
    <RowGroup title="Already on this Mac">
      {models.map((model) => (
        <LocalModelRow key={model.id} model={model} blocked={blocked} />
      ))}
      {onlyThere.length > 0 && (
        <p className="py-3 text-label text-muted">{onlyThereSentence(onlyThere)}</p>
      )}
    </RowGroup>
  );
}

function LocalModelRow({ model, blocked }: { model: LocalModel; blocked: boolean }) {
  const { busy, run } = useAction();
  const nameId = useId();
  const { name, missing } = model;
  const description = [
    `Downloaded by ${model.app}`,
    bytes(model.bytes),
    missing && "A small part is missing",
  ];
  return (
    <Row title={<span id={nameId}>{name}</span>} description={description.filter(Boolean).join(" · ")}>
      {missing ? (
        <DownloadRest missing={missing} blocked={blocked} describedBy={nameId} />
      ) : (
        <Button
          size="sm"
          disabled={busy}
          aria-describedby={nameId}
          onClick={() => void run(() => api.useLocalModel(model.id), `${name} is in use`)}
        >
          {busy ? "Getting ready…" : "Use Model"}
        </Button>
      )}
    </Row>
  );
}

interface DownloadRestProps {
  missing: NonNullable<LocalModel["missing"]>;
  blocked: boolean;
  describedBy: string;
}

/** Downloads what the other app does not have. The row of the model below shows how far it is. */
function DownloadRest({ missing, blocked, describedBy }: DownloadRestProps) {
  const { busy, run } = useAction();
  const loading = useModels((s) =>
    s.models?.some((m) => m.descriptor.id === missing.modelId && m.status.kind === "downloading"),
  );
  return (
    <Button
      size="sm"
      disabled={blocked || busy || loading}
      aria-describedby={describedBy}
      onClick={() => void run(() => api.downloadModel(missing.modelId))}
    >
      Download {bytes(missing.bytes)}
    </Button>
  );
}
