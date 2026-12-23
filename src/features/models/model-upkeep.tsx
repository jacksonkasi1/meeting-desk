import { FolderOpen } from "lucide-react";
import { Button } from "@/components/ui/button";
import { useAction } from "@/hooks/use-action";
import { api } from "@/services/api";
import type { ModelInfo } from "@/types";

/** Rare actions on a model that is on this Mac. */
export function ModelUpkeep({ model: { descriptor, loaded } }: { model: ModelInfo }) {
  const { id, name } = descriptor;
  const { busy, run } = useAction();
  return (
    <div className="flex flex-wrap items-center gap-2">
      <Button size="sm" disabled={busy} onClick={() => void run(() => api.revealModel(id))}>
        <FolderOpen /> Show in Finder
      </Button>
      {loaded && (
        <Button size="sm" disabled={busy} onClick={() => void run(() => api.unloadModel(id), `${name} no longer uses memory`)}>
          Free Up Memory
        </Button>
      )}
    </div>
  );
}
