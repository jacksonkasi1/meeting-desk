import { Check, Download } from "lucide-react";
import { Button, type ButtonProps } from "@/components/ui/button";
import { useAction } from "@/hooks/use-action";
import { bytes } from "@/lib/format";
import { api } from "@/services/api";
import type { ModelInfo } from "@/types";
import { modelBytes } from "./model-facts";

interface ModelActionProps {
  model: ModelInfo;
  blocked: boolean;
  /** Id of the element with the model's name, as many buttons read the same. */
  describedBy: string;
  variant?: ButtonProps["variant"];
}

/** The one thing to do next with this model. */
export function ModelAction({ model, blocked, describedBy, variant }: ModelActionProps) {
  const { descriptor, status, active, unverified } = model;
  const { id, name } = descriptor;
  const { busy, run } = useAction();
  const shared = { "aria-describedby": describedBy, variant };

  switch (status.kind) {
    case "verifying":
      return null;
    case "downloading":
      return (
        <Button {...shared} variant="secondary" disabled={busy} onClick={() => void run(() => api.cancelDownload(id))}>
          Cancel
        </Button>
      );
    case "notInstalled":
    case "failed":
      // An imported model has no address to download it from again.
      if (unverified) return null;
      return (
        <Button {...shared} disabled={blocked || busy} onClick={() => void run(() => api.downloadModel(id))}>
          <Download /> {status.kind === "failed" ? "Try Again" : "Download"}{" "}
          <span className="font-normal tabular-nums">{bytes(modelBytes(descriptor))}</span>
        </Button>
      );
    case "installed":
      if (active) {
        return (
          <span className="flex h-9 items-center gap-1.5 font-medium text-accent-text">
            <Check aria-hidden className="size-4" /> In Use
          </span>
        );
      }
      return (
        <Button {...shared} disabled={busy} onClick={() => void run(() => api.activateModel(id), `${name} is in use`)}>
          {busy ? "Getting ready…" : "Use This Model"}
        </Button>
      );
  }
}
