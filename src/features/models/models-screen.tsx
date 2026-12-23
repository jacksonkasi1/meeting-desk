import { useState } from "react";
import { Page } from "@/components/page";
import { Button } from "@/components/ui/button";
import { ErrorNote, Note } from "@/components/ui/note";
import { useModels } from "@/stores/models";
import { go } from "@/stores/nav";
import { useSettings } from "@/stores/settings";
import { ImportModel } from "./import-model";
import { ModelGroups } from "./model-groups";

export function ModelsScreen() {
  const { models, error, load } = useModels();
  const blocked = useSettings((s) => s.settings?.blockNetwork ?? false);
  const [openId, setOpenId] = useState<string | null>(null);
  const listed = models?.filter((m) => !m.descriptor.bundled);
  return (
    <Page title="AI Models" actions={<ImportModel onImported={setOpenId} />}>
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
          Network access is blocked, so models can't be downloaded. You can still import a model
          file from this Mac.
        </Note>
      )}
      {listed && <ModelGroups models={listed} blocked={blocked} openId={openId} onOpen={setOpenId} />}
    </Page>
  );
}
