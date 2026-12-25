import { Globe, Laptop } from "lucide-react";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { ErrorNote, Note } from "@/components/ui/note";
import { type TabItem, TabList, TabPanel, TabsRoot } from "@/components/ui/tabs";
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

const PLACES: TabItem[] = [
  { id: "mac", label: "On this Mac", icon: <Laptop /> },
  { id: "online", label: "Online, with Codex or a key", icon: <Globe /> },
];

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
  // Only what belongs to one of the two shows. This Mac comes first unless a service is chosen.
  const voice = useSettings((s) => s.settings?.online.voice ?? null);
  const [place, setPlace] = useState(voice ? "online" : "mac");

  const best = (model: ModelInfo) => isSpeech(model) && model.descriptor.name === info?.recommendedSpeechModel;
  const speech = arrangeSpeechModels(listed, best, info?.memoryBytes);
  const [speakers, ...otherSpeakers] = arrangeByUse(listed.filter(isSpeakers));
  return (
    <SetupPage
      step="words"
      title="Who writes down your words"
      text="For recordings and for dictation. A model on this Mac keeps everything here. An online service needs no download, and is sent the sound."
      done={isSettled(readiness)}
    >
      {error && (
        <ErrorNote error={error} className="mb-6" action={<Button size="sm" onClick={() => void load()}>Try again</Button>} />
      )}
      {blocked && <BlockedNote />}
      {readiness.unused && <Note className="mb-6" role="status">{readiness.text}</Note>}
      <TabsRoot value={place} onValueChange={setPlace}>
        <TabList label="Where your words are written" tabs={PLACES} className="mb-6" />
        <TabPanel value="mac" className="animate-fade-in outline-none">
          <ModelPick
            title="Speech model"
            hint={HERE}
            main={speech.main}
            others={speech.groups.flatMap((group) => group.models)}
            othersLabel="Other speech models"
            recommended={best}
            blocked={blocked}
          />
        </TabPanel>
        <TabPanel value="online" className="animate-fade-in outline-none">
          <VoiceToText blocked={blocked} />
        </TabPanel>
      </TabsRoot>
      {/* Speakers are told apart on this Mac, whoever writes the words. */}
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
    </SetupPage>
  );
}
