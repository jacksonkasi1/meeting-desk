import type { ReactNode } from "react";
import { dateTime } from "@/lib/format";
import type { Summary } from "@/types";

interface SummaryTextProps {
  summary: Summary;
  /** Shown beside the line that says how it was made. */
  action?: ReactNode;
}

/** The summary as a short note. Sections with nothing in them are left out. */
export function SummaryText({ summary, action }: SummaryTextProps) {
  const { overview, keyPoints, decisions, actions, atMs, model } = summary;
  const empty = !overview.trim() && keyPoints.length + decisions.length + actions.length === 0;
  return (
    <article aria-label="Summary" className="max-w-2xl pb-12">
      <div data-selectable className="space-y-7 text-reading break-words">
        {empty && <p className="text-muted">Too little was said to summarise.</p>}
        {overview.trim() && <p className="whitespace-pre-line">{overview.trim()}</p>}
        <Section title="Key points" items={keyPoints} />
        <Section title="Decisions" items={decisions} />
        <Section
          title="To-dos"
          items={actions.map(({ text, owner }) => (
            <>
              {text}
              {owner && (
                <span className="block text-label text-muted">
                  <span className="sr-only">For </span>
                  {owner}
                </span>
              )}
            </>
          ))}
        />
      </div>
      <footer className="mt-9 flex min-h-8 items-center justify-between gap-4 text-caption text-muted">
        <p>
          Written {model.name && `by ${model.name} `}on {dateTime(atMs)}. It can contain mistakes, so
          check what matters.
        </p>
        {action}
      </footer>
    </article>
  );
}

function Section({ title, items }: { title: string; items: ReactNode[] }) {
  if (items.length === 0) return null;
  return (
    <section>
      <h2 className="mb-2 text-heading font-semibold">{title}</h2>
      <ul className="list-disc space-y-2 pl-5 marker:text-muted">
        {items.map((item, index) => (
          <li key={index} className="pl-1">
            {item}
          </li>
        ))}
      </ul>
    </section>
  );
}
