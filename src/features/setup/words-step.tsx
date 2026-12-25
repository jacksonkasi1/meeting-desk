import { Button } from "@/components/ui/button";
import { ErrorNote, Note } from "@/components/ui/note";
import { arrangeByUse, arrangeSpeechModels, isSpeakers, isSpeech } from "@/features/models/model-facts";
import { VoiceToText } from "@/features/models/voice-to-text";
import { useModels, useSpeakerModelMissing } from "@/stores/models";
import { useSettings } from "@/stores/settings";
import type { ModelInfo } from "@/types";
import { BlockedNote } from "./blocked-note";
import { ModelPick } from "./model-pick";
import { isSettled } from "./readiness";
import { SetupPage } from "./setup-page";
import { useListedModels, useWordsReadiness } from "./use-readiness";

const HERE = "Nothing you say leaves this Mac. It is downloaded once, and you choose when.";
const SPEAKERS = "A small model that tells people apart, so that a transcript shows who said what.";

/** Who writes down what is said: a model on this Mac, or a service a person chooses. */
export function WordsStep() {
  const { error, load } = useModels();
  const info = useSettings((s) => s.info);
  const blocked = useSettings((s) => s.settings?.blockNetwork ?? false);
  const listed = useListedModels();
  const speakersMissing = useSpeakerModelMissing();
  const readiness = useWordsReadiness();

  const best = (model: ModelInfo) => isSpeech(model) && model.descriptor.name === info?.recommendedSpeechModel;
  const speech = arrangeSpeechModels(listed, best, info?.memoryBytes);
  const [speakers, ...otherSpeakers] = arrangeByUse(listed.filter(isSpeakers));
  return (
    <SetupPage
      step="words"
      title="Who writes down your words"
      text="For recordings and for dictation. A model on this Mac keeps everything here. An online service is quicker to start with, and is sent the sound."
      done={isSettled(readiness)}
    >
      {error && (
        <ErrorNote error={error} className="mb-6" action={<Button size="sm" onClick={() => void load()}>Try again</Button>} />
      )}
      {blocked && <BlockedNote />}
      {readiness.unused && <Note className="mb-6" role="status">{readiness.text}</Note>}
      <ModelPick
        title="On this Mac"
        hint={HERE}
        main={speech.main}
        others={speech.groups.flatMap((group) => group.models)}
        othersLabel="Other speech models"
        recommended={best}
        blocked={blocked}
      />
      {speakersMissing && (
        <ModelPick
          title="Who is speaking"
          hint={SPEAKERS}
          main={speakers}
          others={otherSpeakers}
          othersLabel="Other models for speakers"
          recommended={(model) => model.descriptor.recommended}
          blocked={blocked}
          quiet
        />
      )}
      <VoiceToText blocked={blocked} />
    </SetupPage>
  );
}
