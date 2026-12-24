import { diffWords } from "@/features/transcript/diff";

const LOOK = {
  same: undefined,
  added: "rounded-xs bg-diff-add-soft text-diff-add-text no-underline",
  removed: "rounded-xs mr-0.5 bg-diff-remove-soft text-diff-remove-text",
};

/** Mostly other words: the two versions one after the other are easier to read. */
const TOO_DIFFERENT = 0.6;

/** A text with what is taken out and what is put in marked. */
export function WordDiff({ before, after }: { before: string; after: string }) {
  const parts = diffWords(before, after);
  const same = parts.reduce((sum, { kind, text }) => sum + (kind === "same" ? text.length : 0), 0);
  const rewritten = same < (1 - TOO_DIFFERENT) * Math.max(before.length, after.length);
  if (rewritten && before && after) {
    return (
      <span className="block space-y-1.5">
        <span className="block text-muted">
          <span className="sr-only">Before: </span>
          <del className="decoration-line-strong">{before}</del>
        </span>
        <span className="block">
          <span className="sr-only">After: </span>
          {after}
        </span>
      </span>
    );
  }
  return parts.map(({ kind, text }, index) => {
    if (kind === "same") return <span key={index}>{text}</span>;
    const Tag = kind === "added" ? "ins" : "del";
    return (
      <Tag key={index} className={LOOK[kind]}>
        {text}
      </Tag>
    );
  });
}
