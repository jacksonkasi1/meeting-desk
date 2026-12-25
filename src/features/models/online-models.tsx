import { useEffect } from "react";
import { Button } from "@/components/ui/button";
import { ErrorNote, Note } from "@/components/ui/note";
import { Row, RowGroup } from "@/components/ui/rows";
import { Switch } from "@/components/ui/switch";
import { useAction } from "@/hooks/use-action";
import { ONLINE_APP_IDS } from "@/lib/online-apps";
import { go } from "@/stores/nav";
import { setOnlineSummaries, useOnline } from "@/stores/online";
import { useSettings } from "@/stores/settings";
import { OnlineAppRow } from "./online-app-row";

const HINT =
  "Use their models for questions, changes, summaries and titles, with the account you already have. This needs the internet. Dictation always stays on this Mac.";

/** The AI apps whose online models may answer in place of the one on this Mac. */
export function OnlineModels({ blocked }: { blocked: boolean }) {
  const online = useSettings((s) => s.settings?.online);
  const { apps, error, check } = useOnline();
  const { busy, run } = useAction();
  // The apps would use the internet to answer.
  useEffect(() => {
    if (!blocked) void check();
  }, [blocked, check]);
  if (!online) return null;
  return (
    <RowGroup title="Connect Codex or Antigravity" hint={HINT}>
      {blocked && (
        <Note
          className="my-1 px-0"
          action={
            <Button size="sm" onClick={() => go({ name: "settings", tab: "privacy" })}>
              Open Privacy
            </Button>
          }
        >
          Internet access is blocked in Settings › Privacy, so online models can't be used.
        </Note>
      )}
      {!blocked && error && (
        <ErrorNote
          error={error}
          className="my-1 px-0"
          action={<Button size="sm" onClick={() => void check()}>Try again</Button>}
        />
      )}
      {ONLINE_APP_IDS.map((app) => (
        <OnlineAppRow
          key={app}
          app={app}
          info={apps?.find((info) => info.app === app)}
          online={online}
          blocked={blocked}
        />
      ))}
      {online.assistant && (
        <Row
          title="Write summaries and titles with it"
          description="The words of every new meeting are sent there."
        >
          <Switch
            label="Write summaries and titles with it"
            checked={online.summaries}
            disabled={busy}
            onChange={(on) => void run(() => setOnlineSummaries(on))}
          />
        </Row>
      )}
    </RowGroup>
  );
}
