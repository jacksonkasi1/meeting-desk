import { DraftArea } from "@/components/ui/draft-area";
import { Note } from "@/components/ui/note";
import { Row, RowGroup } from "@/components/ui/rows";
import { Select } from "@/components/ui/select";
import { Switch } from "@/components/ui/switch";
import { ChooseSummaryModel } from "@/features/summary/summary-buttons";
import { useLocalWriterMissing } from "@/stores/models";
import type { WritingSettings as Writing } from "@/types";
import { AppStyles } from "./app-styles";
import type { PanelProps } from "./panel";
import { STYLES } from "./writing-styles";

/** As much as the model is given. */
const MOST = 1000;

/** What happens to dictated words before they are written. */
export function WritingSettings({ settings: { writing }, update }: PanelProps) {
  const missing = useLocalWriterMissing();
  const change = (patch: Partial<Writing>) => update({ writing: { ...writing, ...patch } });
  const { format, fixGrammar, rewrite, style, ownStyle, symbols, sendByVoice, autoSend, appStyles } = writing;
  /** Off is the same as one's own words. */
  const shown = rewrite ? style : "polished";
  return (
    <RowGroup
      title="Dictated text"
      hint="Done on this Mac before your words are written. If it takes too long, or a word would change, they are written as you said them."
    >
      <Row
        title="Tidy up my words"
        description="Fixes grammar and spelling, leaves out “uh” and what you take back, and makes lists of points you count. Your words and what you mean stay the same."
        below={
          missing &&
          (fixGrammar || shown !== "polished") && (
            <Note className="px-0" action={<ChooseSummaryModel size="sm" />}>
              Grammar is fixed once you choose a model on this Mac for summaries.
            </Note>
          )
        }
      >
        <Switch
          label="Tidy up my words"
          checked={format || fixGrammar}
          onChange={(next) => change({ format: next, fixGrammar: next })}
        />
      </Row>
      <Row
        title="Emoji and tags"
        description="“Heart emoji” becomes ❤️, “tag Priya” becomes @Priya, and “slash” with a word a command such as /chart."
      >
        <Switch label="Emoji and tags" checked={symbols} onChange={(next) => change({ symbols: next })} />
      </Row>
      <Row
        title="Send automatically"
        description="Presses Return after everything you dictate, so messages go off at once. Never in terminals, code editors or password fields."
      >
        <Switch label="Send automatically" checked={autoSend} onChange={(next) => change({ autoSend: next })} />
      </Row>
      <Row
        title="Send when I say “send it”"
        description="Presses Return only when you end with “send it”, in the same places."
      >
        <Switch label="Send when I say “send it”" checked={sendByVoice} onChange={(next) => change({ sendByVoice: next })} />
      </Row>
      <Row
        title="Writing style"
        description={
          shown === "own"
            ? "Say how your text should look."
            : shown === "polished"
              ? "Nothing is written anew."
              : "Your sentences are written anew, so check that they still say what you mean."
        }
        below={
          shown === "own" && (
            <DraftArea
              aria-label="How my text should look"
              placeholder="For example: a short, polite email with a greeting, and the main points as a list"
              maxLength={MOST}
              value={ownStyle}
              onCommit={(next) => change({ ownStyle: next })}
            />
          )
        }
      >
        <Select
          label="Writing style"
          value={shown}
          options={STYLES}
          onChange={(next) => change({ style: next, rewrite: true })}
          className="w-40"
        />
      </Row>
      <AppStyles
        styles={rewrite ? appStyles : []}
        usual={shown}
        onChange={(next) => change({ appStyles: next, style: shown, rewrite: true })}
      />
    </RowGroup>
  );
}
