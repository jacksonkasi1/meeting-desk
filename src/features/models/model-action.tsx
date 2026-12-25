import { Download } from "lucide-react";
import { Button, type ButtonProps } from "@/components/ui/button";
import { useAction } from "@/hooks/use-action";
import { writesTranscripts } from "@/lib/voice-services";
import { api } from "@/services/api";
import { useSettings } from "@/stores/settings";
import type { ModelInfo } from "@/types";
import { InUse } from "./in-use";
import { isSpeech } from "./model-facts";

interface ModelActionProps {
  model: ModelInfo;
  blocked: boolean;
  /** Id of the element with the model's name, as many buttons read the same. */
  describedBy: string;
  variant?: ButtonProps["variant"];
}

/** The single primary contextual action for a model. */
export function ModelAction({ model, blocked, describedBy, variant = "secondary" }: ModelActionProps) {
  const { descriptor, status, active, unverified } = model;
  const { id, name } = descriptor;
  const { busy, run } = useAction();
  const voice = useSettings((s) => s.settings?.online.voice);
  const shared = { "aria-describedby": describedBy, size: "sm" as const, variant };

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
          <Download /> {status.kind === "failed" ? "Try Again" : "Download"}
        </Button>
      );
    case "installed":
      if (active) return <InUse resting={isSpeech(model) && !!voice && writesTranscripts(voice)} />;
      return (
        <Button {...shared} disabled={busy} onClick={() => void run(() => api.activateModel(id), `${name} is in use`)}>
          {busy ? "Switching…" : "Use Model"}
        </Button>
      );
  }
}
