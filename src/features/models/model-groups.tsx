import { Button } from "@/components/ui/button";
import { Note } from "@/components/ui/note";
import { RowGroup } from "@/components/ui/rows";
import { onArrowKeys } from "@/hooks/use-arrow-keys";
import { VOICE_SERVICES, takesFiles } from "@/lib/voice-services";
import { useSpeakerModelMissing } from "@/stores/models";
import { useSettings } from "@/stores/settings";
import type { ModelInfo, OnlineSettings, VoiceService } from "@/types";
import {
  arrangeByUse,
  arrangeSpeechModels,
  arrangeSummaryModels,
  isInUse,
  isSearch,
  isSpeakers,
  isSpeech,
  type ModelGroup,
} from "./model-facts";
import { ModelRow } from "./model-row";
import type { ModelSection } from "./model-sections";

interface ModelGroupsProps {
  /** The kind that is shown. */
  section: ModelSection;
  models: ModelInfo[];
  blocked: boolean;
  /** The model whose details are open. */
  openId: string | null;
  onOpen: (id: string | null) => void;
  onGo: (section: ModelSection) => void;
}

const SPEAKERS_HINT = "Finds who is speaking when, so that a transcript shows a name beside the words.";

const SUMMARY_HINT =
  "One model writes the summaries and answers in the Assistant. The recommended one gives the best answers this Mac can run well. Small ones make more mistakes.";

/** Which work is left to the model of this Mac. */
function summaryHint(online?: OnlineSettings): string {
  if (!online?.assistant) return SUMMARY_HINT;
  const { name } = online.assistant;
  return online.summaries
    ? `${name} answers in the Assistant and writes the summaries, online. The model in use here only improves dictated text.`
    : `${name} answers in the Assistant, online. The model in use here writes the summaries. Small ones make more mistakes.`;
}

/** What the speech model of this Mac still does while a service listens. */
function speechHint(voice?: VoiceService | null): string | undefined {
  if (!voice) return undefined;
  const { name } = VOICE_SERVICES[voice];
  return takesFiles(voice)
    ? `Not used while ${name} writes your words.`
    : `Writes files you add, and anything ${name} missed.`;
}

const SEARCH_HINT =
  "Helps the Assistant find what was said by its meaning, even when other words were used.";

interface Arranged {
  groups: (ModelGroup & { hint?: string })[];
  /** The model that stands out: the one in use, or the one to start with. */
  main?: ModelInfo;
  recommended: (model: ModelInfo) => boolean;
}

/** What one kind of model needs on the screen. */
function arrange(section: ModelSection, models: ModelInfo[], macBytes?: number, speechName?: string | null, voice?: VoiceService | null): Arranged {
  const recommended = ({ descriptor }: ModelInfo) => descriptor.recommended;
  switch (section) {
    case "speech": {
      const best = (model: ModelInfo) => isSpeech(model) && model.descriptor.name === speechName;
      const { main, groups } = arrangeSpeechModels(models, best, macBytes);
      // Beside a service it is not the one that is active.
      const used = voice ? "Model on this Mac" : "Active model";
      const first = main && { title: isInUse(main) ? used : "Start here", hint: speechHint(voice), models: [main] };
      return { main, groups: first ? [first, ...groups] : groups, recommended: best };
    }
    case "speakers":
      return {
        groups: [{ title: "Speakers", hint: SPEAKERS_HINT, models: arrangeByUse(models.filter(isSpeakers)) }],
        recommended,
      };
    case "summaries": {
      const summaries = arrangeSummaryModels(models, macBytes);
      return {
        groups: [{ title: "Summaries and Assistant", models: summaries.models }],
        recommended: (model) => model === summaries.recommended,
      };
    }
    case "search":
      return {
        groups: [{ title: "Search", hint: SEARCH_HINT, models: arrangeByUse(models.filter(isSearch)) }],
        recommended,
      };
  }
}

/** The models of one kind: the one in use first, then what is on this Mac, then the rest. */
export function ModelGroups({ section, models, blocked, openId, onOpen, onGo }: ModelGroupsProps) {
  const info = useSettings((s) => s.info);
  const online = useSettings((s) => s.settings?.online);
  const { groups, main, recommended } = arrange(section, models, info?.memoryBytes, info?.recommendedSpeechModel, online?.voice);
  // Said beside the speech model while it is the one thing left to add.
  const speakersMissing = useSpeakerModelMissing() && main !== undefined && isInUse(main);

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
  return (
    <div onKeyDown={onArrowKeys}>
      {speakersMissing && (
        <Note
          className="mb-6"
          action={<Button size="sm" onClick={() => onGo("speakers")}>Show Speakers</Button>}
        >
          Transcripts don't show who spoke yet. Add a model that tells people apart.
        </Note>
      )}
      {groups.map(({ title, hint, models: members }) => (
        // The other tabs hold one group each, and the tab has said its name.
        <RowGroup
          key={title}
          title={title}
          titleHidden={section !== "speech"}
          hint={section === "summaries" ? summaryHint(online) : hint}
        >
          <ul className="@container divide-y divide-line">{members.map(row)}</ul>
        </RowGroup>
      ))}
    </div>
  );
}
