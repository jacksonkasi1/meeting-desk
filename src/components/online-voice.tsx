import { Cloud } from "lucide-react";
import { VOICE_SERVICES } from "@/lib/voice-services";
import { useSettings } from "@/stores/settings";

/** A quiet sign that a service hears this. Nothing while this Mac listens. */
export function OnlineVoice() {
  const voice = useSettings((s) => s.settings?.online.voice ?? null);
  if (!voice) return null;
  return (
    <span className="inline-flex items-center gap-1 text-caption whitespace-nowrap text-muted">
      <Cloud aria-hidden className="size-3.5" /> Sound goes to {VOICE_SERVICES[voice].name}
    </span>
  );
}
