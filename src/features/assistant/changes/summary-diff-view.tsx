import type { SummaryContent } from "@/types";
import { summaryChanges } from "./summary-diff";
import { WordDiff } from "./word-diff";

/** Only the parts of a summary that would be different. */
export function SummaryDiff(contents: { before: SummaryContent; after: SummaryContent }) {
  return (
    <div data-selectable className="space-y-3 break-words">
      {summaryChanges(contents.before, contents.after).map(({ title, lines }) => (
        <section key={title}>
          <h4 className="mb-1 text-caption text-muted">{title}</h4>
          <ul className="space-y-1.5">
            {lines.map(({ before, after }, index) => (
              <li key={index}>
                <WordDiff before={before} after={after} />
              </li>
            ))}
          </ul>
        </section>
      ))}
    </div>
  );
}
