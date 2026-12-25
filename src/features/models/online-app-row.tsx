import { Cloud } from "lucide-react";
import { useId, useState } from "react";
import { Button } from "@/components/ui/button";
import { Row } from "@/components/ui/rows";
import { useAction } from "@/hooks/use-action";
import { ONLINE_APPS } from "@/lib/online-apps";
import { api } from "@/services/api";
import { disconnectOnline, useOnline } from "@/stores/online";
import type { OnlineApp, OnlineAppInfo, OnlineSettings } from "@/types";
import { ConnectOnline } from "./connect-online";
import { OnlineModelChoice } from "./online-model-choice";
import { onlineStatus } from "./online-status";

interface OnlineAppRowProps {
  app: OnlineApp;
  /** Unknown until the app has answered. */
  info?: OnlineAppInfo;
  online: OnlineSettings;
  blocked: boolean;
}

/** One AI app: whether it can be used, and the one thing to do next. */
export function OnlineAppRow({ app, info, online, blocked }: OnlineAppRowProps) {
  const checking = useOnline((s) => s.checking);
  const check = useOnline((s) => s.check);
  const { busy, run } = useAction();
  const [asking, setAsking] = useState(false);
  const nameId = useId();
  const connected = online.connected.includes(app);
  const { name, gives } = ONLINE_APPS[app];
  // With the internet blocked nothing is asked, so what was known may be old.
  const state = blocked ? undefined : info?.state;
  const shared = { size: "sm" as const, "aria-describedby": nameId };

  return (
    <>
      <Row
        title={
          <span className="flex items-center gap-2">
            <Cloud aria-hidden strokeWidth={1.75} className="size-4 shrink-0 text-muted" />
            <span id={nameId}>{name}</span>
          </span>
        }
        description={
          <>
            <p>{gives}</p>
            <p role="status">{onlineStatus({ app, state, connected, blocked, checking })}</p>
          </>
        }
        below={connected && <OnlineModelChoice app={app} info={info} chosen={online.assistant} />}
      >
        {state === "signed_out" && (
          <Button {...shared} disabled={busy} onClick={() => void run(() => api.openOnlineApp(app))}>
            Sign In
          </Button>
        )}
        {state && state !== "ready" && (
          <Button {...shared} disabled={checking} onClick={() => void check()}>
            {checking ? "Checking…" : "Check Again"}
          </Button>
        )}
        {connected ? (
          <Button {...shared} disabled={busy} onClick={() => void run(() => disconnectOnline(app))}>
            Disconnect
          </Button>
        ) : (
          (blocked || state === "ready") && (
            <Button {...shared} disabled={blocked} onClick={() => setAsking(true)}>
              Connect
            </Button>
          )
        )}
      </Row>
      {asking && <ConnectOnline app={app} onClose={() => setAsking(false)} />}
    </>
  );
}
