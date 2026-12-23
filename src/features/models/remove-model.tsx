import { Trash2 } from "lucide-react";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { Confirm } from "@/components/ui/confirm";
import { bytes } from "@/lib/format";
import { api } from "@/services/api";
import { useModels } from "@/stores/models";
import type { ModelInfo } from "@/types";
import { removalSentence, replacementFor } from "./model-facts";

/** Deletes a downloaded model, and says first what that means. */
export function RemoveModel({ model, describedBy }: { model: ModelInfo; describedBy: string }) {
  const [asking, setAsking] = useState(false);
  const replacement = useModels((s) => replacementFor(model, s.models ?? []));
  const working = model.status.kind === "verifying" || model.status.kind === "downloading";
  // Also what an interrupted download left behind.
  if (model.diskBytes === 0 || working) return null;
  const { id, name } = model.descriptor;
  return (
    <>
      <Button variant="ghost" aria-describedby={describedBy} onClick={() => setAsking(true)} className="px-2.5">
        <Trash2 /> Remove{" "}
        <span className="font-normal tabular-nums">{bytes(model.diskBytes)}</span>
      </Button>
      {asking && (
        <Confirm
          title={`Remove ${name}?`}
          confirmLabel="Remove"
          onConfirm={() => api.removeModel(id)}
          onClose={() => setAsking(false)}
        >
          <p>{removalSentence(model, replacement)}</p>
        </Confirm>
      )}
    </>
  );
}
