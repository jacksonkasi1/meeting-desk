import { CheckCircle2, Ellipsis, FolderOpen, MemoryStick, Trash2 } from "lucide-react";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { Menu, MenuItem, MenuSeparator } from "@/components/ui/menu";
import { useAction } from "@/hooks/use-action";
import { bytes } from "@/lib/format";
import { api } from "@/services/api";
import type { ModelInfo } from "@/types";
import { RemoveModel } from "./remove-model";

interface ModelMenuProps {
  model: ModelInfo;
}

/** Secondary technical upkeep and removal actions for a model. */
export function ModelMenu({ model }: ModelMenuProps) {
  const [asking, setAsking] = useState(false);
  const { busy, run } = useAction();
  const { descriptor, status, loaded, diskBytes } = model;
  const { id, name } = descriptor;
  const working = status.kind === "verifying" || status.kind === "downloading";
  const canRemove = diskBytes > 0 && !working;
  const onThisMac = status.kind === "installed";

  // The same room, so that the buttons of all rows stay in line.
  if (!onThisMac && !canRemove) return <span aria-hidden className="w-8" />;
  return (
    <>
      <Menu
        trigger={
          <Button
            variant="ghost"
            aria-label={`More actions for ${name}`}
            className="size-8 px-0 text-muted hover:text-ink"
          >
            <Ellipsis className="size-4" />
          </Button>
        }
      >
        {onThisMac && (
          <MenuItem disabled={busy} onSelect={() => void run(() => api.revealModel(id))}>
            <FolderOpen /> Show in Finder
          </MenuItem>
        )}
        {onThisMac && (
          <MenuItem disabled={busy} onSelect={() => void run(() => api.verifyModel(id), `${name} is intact`)}>
            <CheckCircle2 /> Check Files
          </MenuItem>
        )}
        {loaded && (
          <MenuItem
            disabled={busy}
            onSelect={() => void run(() => api.unloadModel(id), `${name} no longer uses memory`)}
          >
            <MemoryStick /> Free Up Memory
          </MenuItem>
        )}
        {canRemove && (
          <>
            {onThisMac && <MenuSeparator />}
            <MenuItem danger onSelect={() => setAsking(true)}>
              <Trash2 /> Remove ({bytes(diskBytes)})…
            </MenuItem>
          </>
        )}
      </Menu>
      {asking && <RemoveModel model={model} onClose={() => setAsking(false)} />}
    </>
  );
}
