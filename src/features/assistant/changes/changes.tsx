import { Button } from "@/components/ui/button";
import { useProposals } from "@/stores/proposals";
import type { AssistantChange } from "@/types";
import { ChangeCard } from "./change-card";
import { OpenButton } from "./open-button";
import { useChanges } from "./use-changes";

interface ChangesProps {
  messageId: string;
  changes: AssistantChange[];
}

/** What an answer proposes to do. Nothing happens before a person agrees. */
export function Changes({ messageId, changes }: ChangesProps) {
  const { waiting, applyingAll, applyAll, of } = useChanges(messageId, changes);
  // The page that shows them has its own Apply.
  const inPage = useProposals((shown) =>
    waiting.every(({ id }) =>
      Object.values(shown).some((one) => one?.messageId === messageId && one.changeIds.includes(id)),
    ),
  );
  return (
    <div className="mt-3">
      <ul aria-label="Proposed changes" className="space-y-2">
        {changes.map((change) => (
          <li key={change.id}>
            {change.what.kind === "open" ? (
              <OpenButton messageId={messageId} change={change} place={change.what.place} />
            ) : (
              <ChangeCard messageId={messageId} change={change} work={of(change)} />
            )}
          </li>
        ))}
      </ul>
      {((waiting.length > 1 && !inPage) || applyingAll) && (
        <Button size="sm" className="mt-2" disabled={applyingAll} onClick={() => void applyAll()}>
          {applyingAll ? "Applying…" : `Apply all ${waiting.length}`}
        </Button>
      )}
    </div>
  );
}
