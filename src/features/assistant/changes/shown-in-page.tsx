import { Button } from "@/components/ui/button";
import { plural } from "@/lib/format";
import type { ProposedChange } from "@/types";
import { summaryChanges } from "./summary-diff";

const written = (text: string) => text.split("\n").filter((line) => line.trim()).length;

function linesOf(what: ProposedChange): number {
  if (what.kind === "summary") {
    return summaryChanges(what.before, what.after).reduce((sum, { lines }) => sum + lines.length, 0);
  }
  return what.kind === "notes" ? written(what.markdown) || written(what.before) : 0;
}

/** One line for a change that the page beside it shows in its text, where it is decided too. */
export function ShownInPage({ what, onShow }: { what: ProposedChange; onShow: () => void }) {
  const place = what.kind === "summary" ? "the summary" : "my thoughts";
  return (
    <div className="flex items-center gap-3 rounded-card bg-subtle px-3 py-2 text-label">
      <p className="min-w-0 flex-1">
        Suggested change to {place}, <span className="whitespace-nowrap">{plural(linesOf(what), "line")}</span>
      </p>
      <Button variant="link" onClick={onShow}>
        Show
      </Button>
    </div>
  );
}
