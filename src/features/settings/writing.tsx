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
  const { format, fixGrammar, restyle, style, ownStyle, symbols, sendByVoice, autoSend, appStyles } = writing;
  return (
    <RowGroup
      title="Dictated text"
      hint="Done on this Mac before your words are written. If it takes too long, they are written as you said them."
    >
      <Row
        title="Format automatically"
        description="Makes a list of points and tasks, writes numbers as digits, and leaves out “uh” and what you take back."
      >
        <Switch label="Format automatically" checked={format} onChange={(next) => change({ format: next })} />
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
        title="Fix grammar"
        description="Corrects grammar and spelling, and leaves out words you repeat."
        below={
          missing &&
          (fixGrammar || restyle) && (
            <Note className="px-0" action={<ChooseSummaryModel size="sm" />}>
              This starts once you choose a model on this Mac for summaries.
            </Note>
          )
        }
      >
        <Switch label="Fix grammar" checked={fixGrammar} onChange={(next) => change({ fixGrammar: next })} />
      </Row>
      <Row title="Writing style" description="Writes your words in the style you choose.">
        <Switch label="Writing style" checked={restyle} onChange={(next) => change({ restyle: next })} />
      </Row>
      {restyle && (
        <Row
          title="Style"
          description={style === "own" ? "Say how your text should look." : undefined}
          below={
            style === "own" && (
              <DraftArea
                aria-label="My own style"
                placeholder="For example: a short, polite email with a greeting, and the main points as a list"
                maxLength={MOST}
                value={ownStyle}
                onCommit={(next) => change({ ownStyle: next })}
              />
            )
          }
        >
          <Select
            label="Style"
            value={style}
            options={STYLES}
            onChange={(next) => change({ style: next })}
            className="w-40"
          />
        </Row>
      )}
      {restyle && <AppStyles styles={appStyles} usual={style} onChange={(next) => change({ appStyles: next })} />}
    </RowGroup>
  );
}
