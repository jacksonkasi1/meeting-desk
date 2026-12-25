import { useMemo } from "react";
import { CopyButton } from "@/components/ui/copy-button";
import type { AssistantSource } from "@/types";
import { keepTogether, type Piece } from "./keep-together";
import { type Block, closeMarks, type Inline, type Item, parseMarkdown } from "./markdown";
import { SourceChip } from "./source-chip";

interface RichTextProps {
  text: string;
  sources?: AssistantSource[];
  /** It is still being written. */
  unfinished?: boolean;
}

/** Text of the Assistant with its headings, lists and sources. Never HTML. */
export function RichText({ text, sources = [], unfinished = false }: RichTextProps) {
  const blocks = useMemo(() => parseMarkdown(unfinished ? closeMarks(text) : text), [text, unfinished]);
  return (
    <div data-selectable className="space-y-3 break-words">
      {blocks.map((block, index) => (
        <BlockView key={index} block={block} sources={sources} />
      ))}
    </div>
  );
}

function BlockView({ block, sources }: { block: Block; sources: AssistantSource[] }) {
  if (block.kind === "list") {
    const List = block.ordered ? "ol" : "ul";
    return (
      <List
        start={block.ordered && block.start !== 1 ? block.start : undefined}
        className={`${block.ordered ? "list-decimal" : "list-disc"} space-y-1 pl-5 marker:text-muted`}
      >
        {block.items.map((item, index) => (
          <ItemView key={index} item={item} sources={sources} />
        ))}
      </List>
    );
  }
  if (block.kind === "code") return <Code text={block.text} />;
  const words = <Words parts={block.children} sources={sources} />;
  if (block.kind === "heading") return <h3 className="pt-1 font-semibold">{words}</h3>;
  return <p className="whitespace-pre-line">{words}</p>;
}

function Code({ text }: { text: string }) {
  return (
    <div className="relative rounded-control bg-press">
      <pre className="overflow-x-auto py-2.5 pr-11 pl-3 font-mono text-caption whitespace-pre">
        <code>{text}</code>
      </pre>
      <CopyButton label="Copy the code" hint="Copy" text={() => text} className="absolute top-1 right-1" />
    </div>
  );
}

function ItemView({ item, sources }: { item: Item; sources: AssistantSource[] }) {
  return (
    <li className="pl-0.5">
      <Words parts={item.children} sources={sources} />
      {item.lists.map((list, index) => (
        <div key={index} className="mt-1">
          <BlockView block={list} sources={sources} />
        </div>
      ))}
    </li>
  );
}

function Words({ parts, sources }: { parts: Inline[]; sources: AssistantSource[] }) {
  return keepTogether(parts).map((piece, index) =>
    Array.isArray(piece) ? (
      <span key={index} className="whitespace-nowrap">
        {piece.map((one, at) => (
          <PieceView key={at} piece={one} sources={sources} />
        ))}
      </span>
    ) : (
      <PieceView key={index} piece={piece} sources={sources} />
    ),
  );
}

function PieceView({ piece, sources }: { piece: Piece; sources: AssistantSource[] }) {
  if ("source" in piece) {
    const source = sources.find((s) => s.number === piece.source);
    return source && <SourceChip source={source} />;
  }
  const { text, bold, italic, code } = piece;
  if (code) return <code className="rounded-control bg-press px-1 font-mono text-caption">{text}</code>;
  const words = italic ? <em>{text}</em> : text;
  return bold ? <strong className="font-semibold">{words}</strong> : words;
}
