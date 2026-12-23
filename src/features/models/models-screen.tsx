import { ScanSearch } from "lucide-react";
import { useState } from "react";
import { Page } from "@/components/page";
import { Button } from "@/components/ui/button";
import { ErrorNote, Note } from "@/components/ui/note";
import { useModels } from "@/stores/models";
import { go } from "@/stores/nav";
import { useSettings } from "@/stores/settings";
import { ImportModel } from "./import-model";
import { LocalModels } from "./local-models";
import { ModelGroups } from "./model-groups";
import { useLocalModels } from "./use-local-models";

export function ModelsScreen() {
  const { models, error, load } = useModels();
  const blocked = useSettings((s) => s.settings?.blockNetwork ?? false);
  const [openId, setOpenId] = useState<string | null>(null);
  const { found, scanning, scan } = useLocalModels();
  const listed = models?.filter((m) => !m.descriptor.bundled);
  return (
    <Page
      title="AI Models"
      actions={
        <>
          <Button variant="ghost" disabled={scanning} onClick={() => void scan()}>
            <ScanSearch /> {scanning ? "Scanning…" : "Scan This Mac"}
          </Button>
          <ImportModel onImported={setOpenId} />
        </>
      }
    >
      {error && (
        <ErrorNote
          error={error}
          className="mb-6"
          action={<Button size="sm" onClick={() => void load()}>Try again</Button>}
        />
      )}
      {blocked && (
        <Note
          className="mb-6"
          action={
            <Button size="sm" onClick={() => go({ name: "settings", tab: "privacy" })}>
              Open Privacy
            </Button>
          }
        >
          Network access is blocked, so models can't be downloaded. You can still use models
          that are on this Mac.
        </Note>
      )}
      <LocalModels found={found} />
      {listed && <ModelGroups models={listed} blocked={blocked} openId={openId} onOpen={setOpenId} />}
    </Page>
  );
}
