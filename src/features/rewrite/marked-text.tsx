import { DropdownMenu as Radix } from "radix-ui";
import { MENU, MENU_ITEM, MENU_LINE } from "@/components/ui/menu-styles";
import { cn } from "@/lib/cn";
import type { IssueAnswer } from "@/services/rewrite";
import type { TextIssue } from "@/types";
import { pieces } from "./marked";

interface MarkedTextProps {
  text: string;
  issues: TextIssue[];
  onAnswer: (issue: number, answer: IssueAnswer) => void;
}

/** A text with its mistakes underlined. Each one opens a small menu. */
export function MarkedText({ text, issues, onAnswer }: MarkedTextProps) {
  return (
    <p dir="auto" className="text-body leading-relaxed break-words whitespace-pre-wrap select-text">
      {pieces(text, issues).map((piece, at) => {
        const issue = piece.issue === null ? undefined : issues[piece.issue];
        if (piece.issue === null || !issue) return <span key={at}>{piece.text}</span>;
        const index = piece.issue;
        return (
          <Mistake key={at} word={piece.text} issue={issue} onAnswer={(answer) => onAnswer(index, answer)} />
        );
      })}
    </p>
  );
}

interface MistakeProps {
  word: string;
  issue: TextIssue;
  onAnswer: (answer: IssueAnswer) => void;
}

const UNDERLINE = {
  spelling: "decoration-danger",
  grammar: "decoration-accent",
};

function Mistake({ word, issue, onAnswer }: MistakeProps) {
  const kind = issue.kind === "spelling" ? "Spelling" : "Grammar";
  return (
    <Radix.Root>
      <Radix.Trigger
        aria-label={`${kind}: ${word}`}
        className={cn(
          "cursor-pointer rounded-xs underline decoration-wavy decoration-1 underline-offset-4 hover:bg-hover aria-expanded:bg-hover",
          UNDERLINE[issue.kind],
        )}
      >
        {word}
      </Radix.Trigger>
      <Radix.Portal>
        <Radix.Content align="start" sideOffset={4} collisionPadding={8} className={cn(MENU, "max-w-64")}>
          {issue.note && <Radix.Label className="px-2.5 py-1.5 text-caption text-muted">{issue.note}</Radix.Label>}
          {issue.suggestions.map((suggestion, at) => (
            <Radix.Item
              key={suggestion}
              className={cn(MENU_ITEM, "font-medium")}
              onSelect={() => onAnswer({ kind: "fix", suggestion: at })}
            >
              <span dir="auto" className="truncate">
                {suggestion}
              </span>
            </Radix.Item>
          ))}
          {issue.suggestions.length === 0 && !issue.note && (
            <Radix.Label className="px-2.5 py-1.5 text-caption text-muted">No suggestion</Radix.Label>
          )}
          <Radix.Separator className={MENU_LINE} />
          {issue.kind === "spelling" && (
            <Radix.Item className={MENU_ITEM} onSelect={() => onAnswer({ kind: "know" })}>
              Add to Dictionary
            </Radix.Item>
          )}
          <Radix.Item className={MENU_ITEM} onSelect={() => onAnswer({ kind: "dismiss" })}>
            Dismiss
          </Radix.Item>
        </Radix.Content>
      </Radix.Portal>
    </Radix.Root>
  );
}
