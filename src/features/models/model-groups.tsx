import { Note } from "@/components/ui/note";
import { RowGroup } from "@/components/ui/rows";
import { onArrowKeys } from "@/hooks/use-arrow-keys";
import { useSpeakerModelMissing } from "@/stores/models";
import { useSettings } from "@/stores/settings";
import type { ModelInfo } from "@/types";
import { arrangeSpeechModels, isInUse, isSpeech } from "./model-facts";
import { ModelRow } from "./model-row";

interface ModelGroupsProps {
  models: ModelInfo[];
  blocked: boolean;
  /** The model whose details are open. */
  openId: string | null;
  onOpen: (id: string | null) => void;
}

/** The model to use at the top, then every other one in plain groups. */
export function ModelGroups({ models, blocked, openId, onOpen }: ModelGroupsProps) {
  const info = useSettings((s) => s.info);
  const recommended = (model: ModelInfo) =>
    isSpeech(model) && model.descriptor.name === info?.recommendedSpeechModel;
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
  const group = (title: string, members: ModelInfo[]) => (
    <RowGroup key={title} title={title}>
      <ul className="@container divide-y divide-line">{members.map(row)}</ul>
    </RowGroup>
  );
  const speakerGroup = speakers.length > 0 && group("Telling speakers apart", speakers);
  // Beside the speech model while it is the one thing left to add.
  const addSpeakers = useSpeakerModelMissing() && main !== undefined && isInUse(main);
  return (
    <div onKeyDown={onArrowKeys}>
      {main && group(isInUse(main) ? "Turning speech into text" : "Start with this one", [main])}
      {addSpeakers && speakerGroup && (
        <>
          <Note className="mb-4">
            Transcripts don't show who spoke yet. Add the model below to tell people apart.
          </Note>
          {speakerGroup}
        </>
      )}
      {groups.map(({ title, models: members }) => group(title, members))}
      {!addSpeakers && speakerGroup}
    </div>
  );
}
