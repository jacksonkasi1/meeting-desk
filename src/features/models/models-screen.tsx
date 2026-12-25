import { ScanSearch } from "lucide-react";
import { useLayoutEffect, useRef, useState } from "react";
import { Page } from "@/components/page";
import { Button } from "@/components/ui/button";
import { IconButton } from "@/components/ui/icon-button";
import { ErrorNote, Note } from "@/components/ui/note";
import { type TabItem, TabList, TabPanel, TabsRoot } from "@/components/ui/tabs";
import { useModels } from "@/stores/models";
import { go, useNav } from "@/stores/nav";
import { useSettings } from "@/stores/settings";
import type { ModelInfo } from "@/types";
import { ImportModel } from "./import-model";
import { LocalModels } from "./local-models";
import { ModelGroups } from "./model-groups";
import { foundIn, type ModelSection, modelSections, sectionOf } from "./model-sections";
import { OnlineModels } from "./online-models";
import { useLocalModels } from "./use-local-models";
import { VoiceToText } from "./voice-to-text";

const DOT = <span className="ml-1.5 inline-block size-1.5 rounded-full bg-accent align-middle" />;

/** A tab for each kind of model. A dot says that other apps have some of that kind. */
export function ModelsScreen({ show }: { show?: ModelSection }) {
  const { models, error, load } = useModels();
  const blocked = useSettings((s) => s.settings?.blockNetwork ?? false);
  const [openId, setOpenId] = useState<string | null>(null);
  const [chosen, setChosen] = useState<ModelSection>(show ?? "speech");
  const { found, scanning, scan } = useLocalModels();
  const listed = models?.filter((m) => !m.descriptor.bundled) ?? [];
  const sections = modelSections(listed);
  const current = sections.some((s) => s.id === chosen) ? chosen : "speech";

  // A button elsewhere may ask for another tab while this screen is open.
  const route = useNav((s) => s.route);
  const [asked, setAsked] = useState(route);
  if (route !== asked) {
    setAsked(route);
    if (show) setChosen(show);
  }

  // Every tab starts at its top.
  const body = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    if (body.current) body.current.scrollTop = 0;
  }, [current]);

  const showImported = (model: ModelInfo) => {
    setChosen(sectionOf(model));
    setOpenId(model.descriptor.id);
  };
  const tabs: TabItem[] = sections.map((section) => {
    const count = foundIn(section, found?.models ?? []).length;
    const { id, label } = section;
    if (count === 0) return { id, label };
    return { id, label, after: DOT, afterLabel: `${count} already on this Mac` };
  });
  return (
    <TabsRoot value={current} onValueChange={(id) => setChosen(id as ModelSection)} className="h-full">
      <Page
        bodyRef={body}
        header={sections.length > 1 && <TabList label="Kinds of models" tabs={tabs} />}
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
            <ImportModel onImported={showImported} />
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
        {sections.map((section) => (
          <TabPanel key={section.id} value={section.id} className="outline-none">
            {section.id === "speech" && <VoiceToText blocked={blocked} />}
            <LocalModels
              models={foundIn(section, found?.models ?? [])}
              onlyThere={section.id === "speech" ? found?.unusableFrom : undefined}
              blocked={blocked}
            />
            <ModelGroups
              section={section.id}
              models={listed}
              blocked={blocked}
              openId={openId}
              onOpen={setOpenId}
              onGo={setChosen}
            />
            {section.id === "summaries" && <OnlineModels blocked={blocked} />}
          </TabPanel>
        ))}
      </Page>
    </TabsRoot>
  );
}
