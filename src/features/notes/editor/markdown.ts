import { MarkdownManager } from "@tiptap/markdown";
import type { Node, Schema } from "@tiptap/pm/model";
import type { NoteNode } from "@/lib/note-blocks";
import { extensionsFor } from "./extensions";

let manager: MarkdownManager | undefined;

/** The notes a Markdown text stands for. Blank lines in it only separate. */
export function fromMarkdown(schema: Schema, markdown: string): Node[] {
  manager ??= new MarkdownManager({ extensions: extensionsFor("") });
  const text = markdown.trim();
  if (!text) return [];
  try {
    const found = manager.parse(text).content as NoteNode[] | undefined;
    return (found ?? []).map((node) => {
      const made = schema.nodeFromJSON(node);
      made.check();
      return made;
    }).filter((node) => node.type.name !== "paragraph" || node.content.size > 0);
  } catch {
    // Better the words as they are than nothing.
    return text.split(/\n+/).map((line) => schema.node("paragraph", null, schema.text(line)));
  }
}

const MARKDOWN = [
  /^#{1,3} \S/m,
  /^\s*([-*+]|\d+\.) \S/m,
  /^> \S/m,
  /^```/m,
  /\*\*[^\s*][^*]*\*\*/,
  /~~[^\s~][^~]*~~/,
  /\[[^\]]+\]\(https?:\/\//,
];

export const looksLikeMarkdown = (text: string): boolean => MARKDOWN.some((sign) => sign.test(text));

/** The words of a piece of Markdown, for comparing it with a block of the notes. */
export const plainWords = (markdown: string): string =>
  markdown
    .replace(/^\s*((#{1,6}|>|[-*+]|\d+[.)]|\[[ xX]\])(\s+|$)|```\w*)+/gm, "")
    .replace(/\[([^\]]*)\]\([^)]*\)/g, "$1")
    .replace(/[*_~`\\+]/g, "")
    .replace(/&(amp|lt|gt|nbsp);/g, (_, name: string) => ({ amp: "&", lt: "<", gt: ">" })[name] ?? " ")
    .replace(/\s+/g, " ")
    .trim();
