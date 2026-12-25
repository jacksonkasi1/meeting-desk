import { AudioLines } from "lucide-react";
import { useId, useState } from "react";
import { Button } from "@/components/ui/button";
import { Confirm } from "@/components/ui/confirm";
import { VOICE_SERVICES } from "@/lib/voice-services";
import { removeVoiceKey } from "@/stores/online";
import type { VoiceService } from "@/types";
import { ConfirmVoice } from "./confirm-voice";
import { InUse } from "./in-use";
import { OpenAiLogo } from "./provider-icon";
import { VoiceKeyDialog } from "./voice-key-dialog";
import { VoiceRow } from "./voice-row";

interface VoiceKeyRowProps {
  service: VoiceService;
  hasKey: boolean;
  chosen: boolean;
  blocked: boolean;
}

/** A service that a person uses with a key of their own. */
export function VoiceKeyRow({ service, hasKey, chosen, blocked }: VoiceKeyRowProps) {
  const [open, setOpen] = useState<"key" | "use" | "remove" | null>(null);
  const nameId = useId();
  const { name } = VOICE_SERVICES[service];
  const shared = { size: "sm" as const, "aria-describedby": nameId };
  const close = () => setOpen(null);
  return (
    <>
      <VoiceRow
        nameId={nameId}
        icon={service === "openai" ? <OpenAiLogo /> : <AudioLines aria-hidden className="size-5 text-muted" />}
        name={name}
        description={`Online, with your own key. ${name} bills you per minute.${hasKey ? " Your key is saved." : ""}`}
      >
        {hasKey && (
          <Button {...shared} variant="ghost" onClick={() => setOpen("remove")}>
            Remove Key
          </Button>
        )}
        {chosen ? (
          <InUse />
        ) : (
          <Button {...shared} disabled={blocked} onClick={() => setOpen(hasKey ? "use" : "key")}>
            {hasKey ? "Use" : "Add Key"}
          </Button>
        )}
      </VoiceRow>
      {open === "key" && <VoiceKeyDialog service={service} onClose={close} />}
      {open === "use" && <ConfirmVoice service={service} onClose={close} />}
      {open === "remove" && (
        <Confirm
          title={`Remove your ${name} key?`}
          confirmLabel="Remove Key"
          onConfirm={() => removeVoiceKey(service)}
          onClose={close}
        >
          <p>
            {chosen && "This Mac writes your words again. "}
            To stop the key itself from working, delete it in your {name} account too.
          </p>
        </Confirm>
      )}
    </>
  );
}
