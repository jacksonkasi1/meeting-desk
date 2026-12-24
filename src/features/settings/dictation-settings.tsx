import { DictionarySettings } from "./dictionary";
import { FloatingSettings } from "./floating";
import type { PanelProps } from "./panel";
import { WritingSettings } from "./writing";

/** Speaking instead of typing: the floating buttons, how the words are
    written, and names that are often heard wrong. */
export function DictationSettings(props: PanelProps) {
  return (
    <>
      <FloatingSettings {...props} />
      <WritingSettings {...props} />
      <DictionarySettings {...props} />
    </>
  );
}
