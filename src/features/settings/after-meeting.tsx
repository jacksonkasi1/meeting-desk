import { ChooseSummaryModel } from "@/features/summary/summary-buttons";
import { Note } from "@/components/ui/note";
import { Row, RowGroup } from "@/components/ui/rows";
import { Switch } from "@/components/ui/switch";
import { useSummaryModelMissing } from "@/stores/models";
import { OlderMeetings } from "./older-meetings";
import type { PanelProps } from "./panel";

/** What happens to a meeting once its transcript is ready. */
export function AfterMeeting({ settings, update }: PanelProps) {
  const missing = useSummaryModelMissing();
  const { autoSummary, autoTitle } = settings;
  return (
    <RowGroup title="After a meeting">
      <Row title="Summarise meetings automatically">
        <Switch
          label="Summarise meetings automatically"
          checked={autoSummary}
          onChange={(next) => update({ autoSummary: next })}
        />
      </Row>
      <Row
        title="Name meetings automatically"
        description="After what was said. A title you typed always stays."
        below={
          missing &&
          (autoSummary || autoTitle) && (
            <Note className="px-0" action={<ChooseSummaryModel size="sm" />}>
              This starts once you choose a model for summaries.
            </Note>
          )
        }
      >
        <Switch
          label="Name meetings automatically"
          checked={autoTitle}
          onChange={(next) => update({ autoTitle: next })}
        />
      </Row>
      <OlderMeetings />
    </RowGroup>
  );
}
