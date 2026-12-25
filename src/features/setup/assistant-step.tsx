import { arrangeSummaryModels } from "@/features/models/model-facts";
import { OnlineModels } from "@/features/models/online-models";
import { useSettings } from "@/stores/settings";
import { BlockedNote } from "./blocked-note";
import { ModelPick } from "./model-pick";
import { isSettled } from "./readiness";
import { SetupPage } from "./setup-page";
import { useAssistantReadiness, useListedModels } from "./use-readiness";

const HERE = "The recommended one gives the best answers this Mac can run well. Small ones make more mistakes.";

/** Who answers questions and writes summaries. Nobody has to have one. */
export function AssistantStep() {
  const macBytes = useSettings((s) => s.info?.memoryBytes);
  const blocked = useSettings((s) => s.settings?.blockNetwork ?? false);
  const { models, recommended } = arrangeSummaryModels(useListedModels(), macBytes);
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
      <OnlineModels blocked={blocked} />
    </SetupPage>
  );
}
