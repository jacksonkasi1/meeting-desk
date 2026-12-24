import { useId, useState } from "react";
import { StageProgress } from "@/components/stage-progress";
import { Button } from "@/components/ui/button";
import { Dialog } from "@/components/ui/dialog";
import { ErrorNote, Note } from "@/components/ui/note";
import { ChooseSummaryModel } from "@/features/summary/summary-buttons";
import { plural } from "@/lib/format";
import { useSummaryModelMissing } from "@/stores/models";
import { ChangeList } from "./change-list";
import { RequestForm } from "./request-form";
import { useOrganise } from "./use-organise";

const NONE: ReadonlySet<number> = new Set();

/** Changes titles and folders as asked for in words, once a person agrees. */
export function OrganiseDialog({ onClose }: { onClose: () => void }) {
  const id = useId();
  const missing = useSummaryModelMissing();
  const [request, setRequest] = useState("");
  const [skipped, setSkipped] = useState(NONE);
  const { step, error, applying, plan, cancel, apply } = useOrganise(onClose);

  const ask = () => {
    if (!request.trim()) return;
    setSkipped(NONE);
    void plan(request.trim());
  };
  const wanted = step.kind === "review" ? step.changes.filter((_, index) => !skipped.has(index)) : [];

  const footer = {
    ask: (
      <>
        <Button onClick={onClose}>Cancel</Button>
        <Button variant="primary" type="submit" form={id} disabled={!request.trim()}>
          Show Changes
        </Button>
      </>
    ),
    thinking: <Button onClick={cancel}>Cancel</Button>,
    review: (
      <>
        <Button onClick={onClose} disabled={applying}>
          Cancel
        </Button>
        <Button
          variant="primary"
          disabled={applying || wanted.length === 0}
          onClick={() => void apply(wanted)}
        >
          {applying ? "Applying…" : `Apply ${plural(wanted.length, "Change")}`}
        </Button>
      </>
    ),
  }[step.kind];

  return (
    <Dialog
      open
      onOpenChange={(open) => !open && !applying && onClose()}
      title="Organise meetings"
      description={
        step.kind === "review"
          ? "Untick what you don't want. Nothing changes until you apply it."
          : "Meeting Desk suggests new titles and folders. You decide what changes."
      }
      className="max-w-xl"
      footer={missing ? <ChooseSummaryModel variant="primary" /> : footer}
    >
      {missing ? (
        <p>This needs a model for summaries. It works on this Mac.</p>
      ) : (
        <>
          {error && <ErrorNote error={error} className="mb-4" />}
          {step.kind === "ask" && (
            <>
              {step.nothingFound && (
                <Note role="status" className="mb-4">
                  No changes found. Try saying it another way.
                </Note>
              )}
              <RequestForm id={id} value={request} onChange={setRequest} onSubmit={ask} />
            </>
          )}
          {step.kind === "thinking" && (
            <div role="status">
              <p className="mb-4 font-medium break-words">“{request.trim()}”</p>
              <StageProgress label="Looking through your meetings" value={null} />
            </div>
          )}
          {step.kind === "review" && (
            <ChangeList changes={step.changes} skipped={skipped} onSkip={setSkipped} />
          )}
        </>
      )}
    </Dialog>
  );
}
