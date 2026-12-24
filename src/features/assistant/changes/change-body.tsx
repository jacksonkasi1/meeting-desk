import type { ReactNode } from "react";
import type { ProposedChange } from "@/types";
import { RichText } from "../rich-text";
import { Becomes } from "./becomes";
import { LibraryRows } from "./library-rows";
import { SummaryDiff } from "./summary-diff-view";
import { WordDiff } from "./word-diff";

interface ChangeBodyProps {
  what: Exclude<ProposedChange, { kind: "open" }>;
  skip: ReadonlySet<number>;
  /** Missing once it is decided. */
  onSkip?: (skip: ReadonlySet<number>) => void;
}

/** What would be different afterwards. */
export function ChangeBody({ what, skip, onSkip }: ChangeBodyProps): ReactNode {
  switch (what.kind) {
    case "library":
      return <LibraryRows changes={what.plan.changes} skipped={skip} onSkip={onSkip} />;
    case "createFolder":
      return what.name;
    case "renameFolder":
    case "speaker":
      return <Becomes before={what.currentName} after={what.newName} />;
    case "deleteFolder":
      return <WithNote note="The meetings in it are kept.">{what.name}</WithNote>;
    case "summary":
      return <SummaryDiff before={what.before} after={what.after} />;
    case "notes":
      return <NotesChange what={what} />;
    case "mergeSpeakers":
      return <Becomes before={what.fromName} after={what.intoName} />;
    case "passage":
      return (
        <p data-selectable className="break-words">
          <WordDiff before={what.before} after={what.after} />
        </p>
      );
    case "summarise":
      return (
        <ul className="space-y-1">
          {what.meetings.map(({ meetingId, title }) => (
            <li key={meetingId} className="truncate">
              {title}
            </li>
          ))}
        </ul>
      );
    case "transcribeAgain":
      return <WithNote note="The transcript there is now stays in its history.">{what.meeting.title}</WithNote>;
    case "deleteMeeting":
      return <WithNote note="It goes to the Trash for 30 days.">{what.meeting.title}</WithNote>;
  }
}

function WithNote({ note, children }: { note: string; children: string }) {
  return (
    <>
      <p className="break-words">{children}</p>
      <p className="mt-0.5 text-caption text-muted">{note}</p>
    </>
  );
}

function NotesChange({ what }: { what: Extract<ProposedChange, { kind: "notes" }> }) {
  const { spot, before, markdown } = what;
  return (
    <div className="space-y-2">
      {spot.kind === "after" && spot.text && (
        <p className="truncate text-caption text-muted">After “{spot.text}”</p>
      )}
      {before.trim() && (
        <p className="break-words whitespace-pre-line text-muted">
          <span className="sr-only">Before: </span>
          <del className="line-clamp-6 decoration-line-strong">{before.trim()}</del>
        </p>
      )}
      {markdown.trim() && <RichText text={markdown} />}
    </div>
  );
}
