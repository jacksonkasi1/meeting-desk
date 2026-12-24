import { ScanSearch } from "lucide-react";
import { useRef, useState } from "react";
import { Page } from "@/components/page";
import { Button } from "@/components/ui/button";
import { IconButton } from "@/components/ui/icon-button";
import { ErrorNote, Note } from "@/components/ui/note";
import { SectionNav } from "@/components/ui/section-nav";
import { useSections } from "@/hooks/use-sections";
import { useModels } from "@/stores/models";
import { go } from "@/stores/nav";
import { useSettings } from "@/stores/settings";
import { ImportModel } from "./import-model";
import { LocalModels } from "./local-models";
import { ModelGroups } from "./model-groups";
import { type ModelSection, modelSections } from "./model-sections";
import { useLocalModels } from "./use-local-models";

export function ModelsScreen({ show }: { show?: "summaries" }) {
  const { models, error, load } = useModels();
  const blocked = useSettings((s) => s.settings?.blockNetwork ?? false);
  const [openId, setOpenId] = useState<string | null>(null);
  const { found, scanning, scan } = useLocalModels();
  const listed = models?.filter((m) => !m.descriptor.bundled);
  const body = useRef<HTMLDivElement>(null);
  const { current, goTo } = useSections<ModelSection>(body, "speech");
  const sections = modelSections(listed ?? []);
  return (
    <Page
      bodyRef={body}
      header={
        sections.length > 1 && (
          <SectionNav label="Kinds of models" sections={sections} current={current} onGo={goTo} />
        )
      }
      title="AI Models"
      actions={
        <>
          <IconButton
            label="Scan This Mac"
            hint={scanning ? "Looking for models…" : "Find models that are already on this Mac"}
            disabled={scanning}
            onClick={() => void scan()}
          >
            <ScanSearch className={scanning ? "animate-pulse" : undefined} />
          </IconButton>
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
      {listed && (
        <ModelGroups
          models={listed}
          blocked={blocked}
          openId={openId}
          onOpen={setOpenId}
          showSummaries={show === "summaries"}
        />
      )}
    </Page>
  );
}
