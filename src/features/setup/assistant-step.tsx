import { arrangeByUse, arrangeSummaryModels, isPresent, isSearch } from "@/features/models/model-facts";
import { OnlineModels } from "@/features/models/online-models";
import { useSettings } from "@/stores/settings";
import { BlockedNote } from "./blocked-note";
import { ModelPick } from "./model-pick";
import { isSettled } from "./readiness";
import { SetupPage } from "./setup-page";
import { useAssistantReadiness, useListedModels } from "./use-readiness";

const HERE = "The recommended one gives the best answers this Mac can run well. Small ones make more mistakes.";

const SEARCH =
  "Optional. A small model that helps the Assistant find what was said by its meaning, even when other words were used.";

/** Who answers questions and writes summaries. Nobody has to have one. */
export function AssistantStep() {
  const macBytes = useSettings((s) => s.info?.memoryBytes);
  const blocked = useSettings((s) => s.settings?.blockNetwork ?? false);
  const listed = useListedModels();
  const { models, recommended } = arrangeSummaryModels(listed, macBytes);
  const [search, ...otherSearch] = arrangeByUse(listed.filter(isSearch));
  // Offered while there is none. Afterwards it is found in AI Models.
  const searchMissing = !listed.some((model) => isSearch(model) && isPresent(model));
  const readiness = useAssistantReadiness();
  const [main, ...others] = models;
  return (
    <SetupPage
      step="assistant"
      title="The Assistant and summaries"
      text="One model answers your questions about meetings and writes their summaries. This is optional: recording and dictation work without it."
      done={isSettled(readiness)}
    >
      {blocked && <BlockedNote />}
      <ModelPick
        title="On this Mac"
        hint={HERE}
        main={main}
        others={others}
        othersLabel="Other models"
        recommended={(model) => model === recommended}
        blocked={blocked}
      />
      {searchMissing && (
        <ModelPick
          title="Find by meaning"
          hint={SEARCH}
          main={search}
          others={otherSearch}
          othersLabel="Other models for search"
          recommended={(model) => model.descriptor.recommended}
          blocked={blocked}
          quiet
        />
      )}
      <OnlineModels blocked={blocked} />
    </SetupPage>
  );
}
