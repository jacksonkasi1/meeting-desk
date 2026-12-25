import { Laptop } from "lucide-react";
import { useId } from "react";
import { Button } from "@/components/ui/button";
import { ErrorNote, Note } from "@/components/ui/note";
import { RowGroup } from "@/components/ui/rows";
import { useAction } from "@/hooks/use-action";
import { useResource } from "@/hooks/use-resource";
import { VOICE_SERVICES } from "@/lib/voice-services";
import { api } from "@/services/api";
import { useModels } from "@/stores/models";
import { go } from "@/stores/nav";
import { chooseVoice } from "@/stores/online";
import { useSettings } from "@/stores/settings";
import type { VoiceService } from "@/types";
import { isInUse, isSpeech } from "./model-facts";
import { InUse } from "./in-use";
import { VoiceCodexRow } from "./voice-codex-row";
import { VoiceKeyRow } from "./voice-key-row";
import { VoiceRow } from "./voice-row";

const HINT =
  "Who writes down what you say, in dictations and recordings. Speakers are always told apart on this Mac. Antigravity has no voice for other apps.";

const KEY_SERVICES: VoiceService[] = ["deepgram", "openai"];

/** Who turns speech into words: this Mac, or a service the person chose. */
export function VoiceToText({ blocked }: { blocked: boolean }) {
  const online = useSettings((s) => s.settings?.online);
  // A key that is saved or removed also counts as changed settings.
  const { data: services, error, reload } = useResource(api.voiceServices, "settings-changed");
  if (!online) return null;
  const { voice, connected } = online;
  const hasKey = (service: VoiceService) => services?.some((s) => s.service === service && s.ready) ?? false;
  return (
    <RowGroup title="Voice to text" hint={HINT}>
      {blocked && voice && (
        <Note
          className="my-1 px-0"
          action={<Button size="sm" onClick={() => go({ name: "settings", tab: "privacy" })}>Open Privacy</Button>}
        >
          Internet access is blocked, so {VOICE_SERVICES[voice].name} can't write your words. Choose
          On this Mac, or allow internet access.
        </Note>
      )}
      {error && (
        <ErrorNote error={error} className="my-1 px-0" action={<Button size="sm" onClick={reload}>Try again</Button>} />
      )}
      <ThisMac chosen={!voice} />
      <VoiceCodexRow connected={connected.includes("codex")} chosen={voice === "codex"} blocked={blocked} />
      {KEY_SERVICES.map((service) => (
        <VoiceKeyRow
          key={service}
          service={service}
          hasKey={hasKey(service)}
          chosen={voice === service}
          blocked={blocked}
        />
      ))}
    </RowGroup>
  );
}

function ThisMac({ chosen }: { chosen: boolean }) {
  const model = useModels((s) => s.models?.find((m) => isSpeech(m) && isInUse(m))?.descriptor.name);
  const { busy, run } = useAction();
  const nameId = useId();
  return (
    <VoiceRow
      nameId={nameId}
      icon={<Laptop aria-hidden className="size-5 text-muted" />}
      name="On this Mac"
      description={`${model ? `Written by ${model}.` : "Needs a speech model."} No sound is sent.`}
    >
      {chosen ? (
        <InUse />
      ) : (
        <Button size="sm" aria-describedby={nameId} disabled={busy} onClick={() => void run(() => chooseVoice(null))}>
          Use
        </Button>
      )}
    </VoiceRow>
  );
}
