import { type FormEvent, useId, useState } from "react";
import { Button } from "@/components/ui/button";
import { Dialog } from "@/components/ui/dialog";
import { Field } from "@/components/ui/field";
import { Input } from "@/components/ui/input";
import { ErrorNote } from "@/components/ui/note";
import { VOICE_SERVICES } from "@/lib/voice-services";
import { api, toAppError } from "@/services/api";
import type { AppError, VoiceService } from "@/types";

/** Takes a key once. It is checked, saved, and never shown again. */
export function VoiceKeyDialog({ service, onClose }: { service: VoiceService; onClose: () => void }) {
  const { name } = VOICE_SERVICES[service];
  const id = useId();
  const [key, setKey] = useState("");
  const [error, setError] = useState<AppError | null>(null);
  const [busy, setBusy] = useState(false);
  const ready = key.trim() !== "" && !busy;

  const submit = async (event: FormEvent) => {
    event.preventDefault();
    if (!ready) return;
    setBusy(true);
    setError(null);
    try {
      await api.saveVoiceKey(service, key.trim());
      onClose();
    } catch (cause) {
      setError(toAppError(cause));
      setBusy(false);
    }
  };

  return (
    <Dialog
      open
      onOpenChange={(open) => !open && !busy && onClose()}
      title={`Add your ${name} key`}
      className="max-w-sm"
      footer={
        <>
          <Button disabled={busy} onClick={onClose}>Cancel</Button>
          <Button variant="primary" type="submit" form={id} disabled={!ready}>
            {busy ? "Checking…" : "Save Key"}
          </Button>
        </>
      }
    >
      <form id={id} onSubmit={(event) => void submit(event)}>
        <Field
          label="Key"
          htmlFor={`${id}-key`}
          hint={`Sign in to your ${name} account in the browser, create an API key there and copy it. It is checked with ${name} without sending any sound, then kept encrypted on this Mac.`}
        >
          <Input
            id={`${id}-key`}
            type="password"
            autoFocus
            value={key}
            onChange={(event) => setKey(event.target.value)}
          />
        </Field>
        {error && <ErrorNote error={error} className="mt-3" />}
      </form>
    </Dialog>
  );
}
