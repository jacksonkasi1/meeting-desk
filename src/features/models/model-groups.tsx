import { Note } from "@/components/ui/note";
import { RowGroup } from "@/components/ui/rows";
import { sectionMark } from "@/hooks/use-sections";
import { onArrowKeys } from "@/hooks/use-arrow-keys";
import { useSpeakerModelMissing } from "@/stores/models";
import { useSettings } from "@/stores/settings";
import type { ModelInfo } from "@/types";
import { arrangeSpeechModels, arrangeSummaryModels, isInUse, isSpeech } from "./model-facts";
import { ModelRow } from "./model-row";
import type { ModelSection } from "./model-sections";

interface ModelGroupsProps {
  models: ModelInfo[];
  blocked: boolean;
  /** The model whose details are open. */
  openId: string | null;
  onOpen: (id: string | null) => void;
  /** Starts at the models that write summaries. */
  showSummaries?: boolean;
}

const SUMMARY_HINT =
  "One model writes the summaries and answers in the Assistant. The recommended one gives the best answers this Mac can run well. Small ones make more mistakes.";

const toTop = (element: HTMLElement | null) => element?.scrollIntoView({ block: "start" });

/** Compact groups: active/recommended model first, installed next, then available, speakers and summaries. */
export function ModelGroups({ models, blocked, openId, onOpen, showSummaries }: ModelGroupsProps) {
  const info = useSettings((s) => s.info);
  const summaries = arrangeSummaryModels(models, info?.memoryBytes);
  const recommended = (model: ModelInfo) =>
    model === summaries.recommended ||
    (isSpeech(model) && model.descriptor.name === info?.recommendedSpeechModel);
  const { main, groups } = arrangeSpeechModels(models, recommended, info?.memoryBytes);
  const speakers = models.filter((m) => m.descriptor.purpose === "speaker_diarization");

  const row = (model: ModelInfo) => {
    const { id } = model.descriptor;
    const open = id === openId;
    return (
      <ModelRow
        key={id}
        model={model}
        main={model === main}
        recommended={recommended(model)}
        blocked={blocked}
        open={open}
        onToggle={() => onOpen(open ? null : id)}
      />
    );
  };
  const group = (section: ModelSection, title: string, members: ModelInfo[], hint?: string) => (
    <div key={title} {...sectionMark(section)} className="scroll-mt-4">
      <RowGroup title={title} hint={hint}>
        <ul className="@container divide-y divide-line">{members.map(row)}</ul>
      </RowGroup>
    </div>
  );
  const speakerGroup = speakers.length > 0 && group("speakers", "Speakers", speakers);
  // Beside the speech model while it is the one thing left to add.
  const addSpeakers = useSpeakerModelMissing() && main !== undefined && isInUse(main);
  return (
    <div onKeyDown={onArrowKeys}>
      {main && group("speech", isInUse(main) ? "Active model" : "Start here", [main])}
      {addSpeakers && speakerGroup && (
        <>
          <Note className="mb-4">
            Transcripts don't show who spoke yet. Add the model below to tell people apart.
          </Note>
          {speakerGroup}
        </>
      )}
      {groups.map(({ title, models: members }) => group("speech", title, members))}
      {!addSpeakers && speakerGroup}
      {summaries.models.length > 0 && (
        <div ref={showSummaries ? toTop : undefined}>
          {group("summaries", "Summaries and Assistant", summaries.models, SUMMARY_HINT)}
        </div>
      )}
    </div>
  );
}
