import { Laptop, Plug, SlidersHorizontal } from "lucide-react";
import { type ReactNode, useEffect, useId } from "react";
import { OnlineAppIcon } from "@/components/online-app-icon";
import { onArrowKeys } from "@/hooks/use-arrow-keys";
import { modelsOf, ONLINE_APP_IDS, ONLINE_APPS } from "@/lib/online-apps";
import { useModels } from "@/stores/models";
import { go } from "@/stores/nav";
import { answerHere, answerOnline, checkUnlessReady, useOnline } from "@/stores/online";
import { useSettings } from "@/stores/settings";
import { attempt } from "@/stores/toasts";
import type { OnlineApp } from "@/types";
import { Choice } from "./choice";

const NO_APPS: OnlineApp[] = [];

/** The models of this Mac, then those of each connected app. */
export function ModelList({ onDone }: { onDone: () => void }) {
  const models = useModels((s) => s.models) ?? [];
  const chosen = useSettings((s) => s.settings?.online.assistant ?? null);
  const connected = useSettings((s) => s.settings?.online.connected ?? NO_APPS);
  const blocked = useSettings((s) => s.settings?.blockNetwork ?? false);
  const here = models.filter((m) => m.descriptor.purpose === "summary" && m.status.kind === "installed");
  useEffect(() => {
    if (!blocked) checkUnlessReady(connected);
  }, [connected, blocked]);

  const choose = (action: () => Promise<unknown>) => () => {
    onDone();
    void attempt(action);
  };
  const others = ONLINE_APP_IDS.filter((app) => !connected.includes(app));
  return (
    <div onKeyDown={onArrowKeys}>
      {here.length > 0 && (
        <Section title="On this Mac">
          {here.map((model) => (
            <Choice
              key={model.descriptor.id}
              icon={Laptop}
              on={!chosen && model.active}
              onClick={choose(() => answerHere(model))}
            >
              {model.descriptor.name}
            </Choice>
          ))}
        </Section>
      )}
      {connected.map((app) => (
        <OnlineSection key={app} app={app} blocked={blocked} choose={choose} />
      ))}
      <div className="mt-1 border-t border-line pt-1">
        {others.length > 0 && (
          <Choice
            icon={Plug}
            onClick={() => {
              onDone();
              go({ name: "settings", tab: "apps" });
            }}
          >
            Connect {others.map((app) => ONLINE_APPS[app].name).join(" or ")}…
          </Choice>
        )}
        <Choice
          icon={SlidersHorizontal}
          onClick={() => {
            onDone();
            go({ name: "models", show: "summaries" });
          }}
        >
          Manage models…
        </Choice>
      </div>
    </div>
  );
}

interface OnlineSectionProps {
  app: OnlineApp;
  blocked: boolean;
  choose: (action: () => Promise<unknown>) => () => void;
}

function OnlineSection({ app, blocked, choose }: OnlineSectionProps) {
  const info = useOnline((s) => s.apps?.find((one) => one.app === app));
  const checking = useOnline((s) => s.checking);
  const chosen = useSettings((s) => s.settings?.online.assistant ?? null);
  const { name } = ONLINE_APPS[app];
  const said = blocked
    ? "Internet access is blocked."
    : info?.state === "ready"
      ? null
      : checking
        ? "Looking for models…"
        : info?.state === "signed_out"
          ? `Sign in to ${ONLINE_APPS[app].comesWith} again.`
          : `${name} didn't answer.`;
  return (
    <Section title={`${name}, online`}>
      {modelsOf(app, info, chosen).map((model) => (
        <Choice
          key={model.id}
          picture={<OnlineAppIcon app={app} />}
          on={chosen?.app === app && chosen.id === model.id}
          disabled={blocked}
          onClick={choose(() => answerOnline(model))}
        >
          {model.name}
        </Choice>
      ))}
      {said && <p role="status" className="px-2.5 py-1.5 text-label text-muted">{said}</p>}
    </Section>
  );
}

function Section({ title, children }: { title: string; children: ReactNode }) {
  const id = useId();
  return (
    <section aria-labelledby={id}>
      <h3 id={id} className="px-2.5 pt-2 pb-1 text-caption text-muted">{title}</h3>
      {children}
    </section>
  );
}
