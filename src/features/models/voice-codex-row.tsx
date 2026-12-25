import { useId, useState } from "react";
import { OnlineAppIcon } from "@/components/online-app-icon";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { useAction } from "@/hooks/use-action";
import { api } from "@/services/api";
import { useOnline } from "@/stores/online";
import { useSettings } from "@/stores/settings";
import { ConfirmVoice } from "./confirm-voice";
import { ConnectOnline } from "./connect-online";
import { InUse } from "./in-use";
import { onlineStatus } from "./online-status";
import { VoiceRow } from "./voice-row";

const isConnected = () => useSettings.getState().settings?.online.connected.includes("codex") ?? false;
const stateNow = () => useOnline.getState().apps?.find(({ app }) => app === "codex")?.state;

interface VoiceCodexRowProps {
  connected: boolean;
  chosen: boolean;
  blocked: boolean;
}

/**
 * The live voice of Codex. Connecting Codex and sending it sound are two
 * questions, asked one after the other in the same place.
 */
export function VoiceCodexRow({ connected, chosen, blocked }: VoiceCodexRowProps) {
  const [asking, setAsking] = useState<"connect" | "use" | "use-connected" | null>(null);
  /** Codex is only looked for once a person wants it. */
  const [wanted, setWanted] = useState(false);
  const { checking, check, error } = useOnline();
  const state = useOnline((s) => s.apps?.find(({ app }) => app === "codex")?.state);
  const { busy, run } = useAction();
  const nameId = useId();
  const shared = { size: "sm" as const, "aria-describedby": nameId };

  const use = async () => {
    if (connected) return setAsking("use");
    setWanted(true);
    if (stateNow() !== "ready") await check();
    if (stateNow() === "ready") setAsking("connect");
  };
  // It also closes when the person changed their mind.
  const afterConnecting = () => setAsking(isConnected() ? "use-connected" : null);
  const notReady = wanted && !connected && !blocked && !checking && state !== undefined && state !== "ready";
  return (
    <>
      <VoiceRow
        nameId={nameId}
        icon={<OnlineAppIcon app="codex" className="size-5" />}
        name="Codex"
        badge={<Badge>Experimental</Badge>}
        description={
          <>
            <p>Online, with your ChatGPT plan. For dictation and live words.</p>
            {!connected && (
              <p role="status">
                {wanted && checking
                  ? "Checking…"
                  : notReady
                    ? onlineStatus({ app: "codex", state, connected, blocked, checking })
                    : wanted && error
                      ? error.message
                      : "Not connected yet. You are asked twice: to connect Codex, then to send it sound."}
              </p>
            )}
          </>
        }
      >
        {notReady && state === "signed_out" && (
          <Button {...shared} disabled={busy} onClick={() => void run(() => api.openOnlineApp("codex"))}>
            Sign In
          </Button>
        )}
        {chosen ? (
          <InUse />
        ) : (
          <Button {...shared} disabled={blocked || (checking && !connected)} onClick={() => void use()}>
            {connected ? "Use" : notReady ? "Check Again" : "Connect and Use"}
          </Button>
        )}
      </VoiceRow>
      {asking === "connect" && <ConnectOnline app="codex" onClose={afterConnecting} />}
      {asking?.startsWith("use") && (
        <ConfirmVoice service="codex" justConnected={asking === "use-connected"} onClose={() => setAsking(null)} />
      )}
    </>
  );
}
