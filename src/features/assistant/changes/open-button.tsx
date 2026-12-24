import { ArrowRight } from "lucide-react";
import { Button } from "@/components/ui/button";
import { api } from "@/services/api";
import type { AppPlace, AssistantChange } from "@/types";
import { openPlace } from "../open-place";
import { placeLabel } from "./describe";

interface OpenButtonProps {
  messageId: string;
  change: AssistantChange;
  place: AppPlace;
}

/** Goes somewhere in the app. It changes nothing, so it can be used again. */
export function OpenButton({ messageId, change, place }: OpenButtonProps) {
  const open = () => {
    openPlace(place);
    // Only a note for the conversation; going there does not depend on it.
    if (change.state === "proposed") {
      void api.settleAssistantChange(messageId, change.id, "applied").catch(() => undefined);
    }
  };
  return (
    <Button size="sm" onClick={open} className="max-w-full">
      <span className="truncate">{placeLabel(place)}</span>
      <ArrowRight aria-hidden />
    </Button>
  );
}
