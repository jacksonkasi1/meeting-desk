import { DraftArea } from "@/components/ui/draft-area";
import { Note } from "@/components/ui/note";
import { Row, RowGroup } from "@/components/ui/rows";
import { Select } from "@/components/ui/select";
import { Switch } from "@/components/ui/switch";
import { ChooseSummaryModel } from "@/features/summary/summary-buttons";
import { useSummaryModelMissing } from "@/stores/models";
import type { WritingSettings as Writing, WritingStyle } from "@/types";
import type { PanelProps } from "./panel";

const STYLES: { value: WritingStyle; label: string }[] = [
  { value: "polished", label: "Clear" },
  { value: "professional", label: "Professional" },
  { value: "casual", label: "Casual" },
  { value: "short", label: "Short" },
  { value: "own", label: "My own" },
];

/** As much as the model is given. */
const MOST = 1000;

/** What happens to dictated words before they are written. */
export function WritingSettings({ settings: { writing }, update }: PanelProps) {
  const missing = useSummaryModelMissing();
  const change = (patch: Partial<Writing>) => update({ writing: { ...writing, ...patch } });
  const { format, fixGrammar, restyle, style, ownStyle } = writing;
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
        title="Fix grammar"
        description="Corrects grammar and spelling, and leaves out words you repeat."
        below={
          missing &&
          (fixGrammar || restyle) && (
            <Note className="px-0" action={<ChooseSummaryModel size="sm" />}>
              This starts once you choose a model for summaries.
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
    </RowGroup>
  );
}
