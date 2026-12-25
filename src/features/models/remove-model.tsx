import { Confirm } from "@/components/ui/confirm";
import { api } from "@/services/api";
import { useModels } from "@/stores/models";
import type { ModelInfo } from "@/types";
import { removalSentence, replacementFor } from "./model-facts";

/** Asks before a model is removed, wherever that is done. */
export function RemoveModel({ model, onClose }: { model: ModelInfo; onClose: () => void }) {
  const replacement = useModels((s) => replacementFor(model, s.models ?? []));
  const { id, name } = model.descriptor;
  return (
    <Confirm
      title={`Remove ${name}?`}
      confirmLabel="Remove Model"
      onConfirm={() => api.removeModel(id)}
      onClose={onClose}
    >
      <p>{removalSentence(model, replacement)}</p>
    </Confirm>
  );
}
