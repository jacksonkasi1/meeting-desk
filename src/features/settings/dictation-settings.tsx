import { DictationHistory } from "./dictation-history";
import { DictionarySettings } from "./dictionary";
import { FloatingSettings } from "./floating";
import type { PanelProps } from "./panel";
import { VoiceShortcutSettings } from "./voice-shortcuts";
import { WritingSettings } from "./writing";

/** Speaking instead of typing: the floating buttons, how the words are
    written, texts and names of one's own, and what is kept. */
export function DictationSettings(props: PanelProps) {
  return (
    <>
      <FloatingSettings {...props} />
      <WritingSettings {...props} />
      <VoiceShortcutSettings {...props} />
      <DictionarySettings {...props} />
      <DictationHistory {...props} />
    </>
  );
}
