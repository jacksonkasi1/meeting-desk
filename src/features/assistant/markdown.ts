/** The little Markdown answers use. Anything else stays as it was written. */
export type Inline =
  | { kind: "text"; text: string }
  | { kind: "code"; text: string }
  | { kind: "bold" | "italic"; children: Inline[] }
  | { kind: "source"; number: number };

export interface Item {
  children: Inline[];
  /** Lists inside this one. */
  lists: List[];
}

interface List {
  kind: "list";
  ordered: boolean;
  start: number;
  items: Item[];
}

export type Block = List | { kind: "code"; text: string } | { kind: "heading" | "paragraph"; children: Inline[] };

const HEADING = /^\s{0,3}#{1,6}\s+(.*?)\s*#*$/;
const ITEM = /^(\s*)(?:[-*+•]|(\d{1,4})[.)])\s+(?:\[[ xX]\]\s+)?(.*)$/;
const RULE = /^\s*([-*_])(?:\s*\1){2,}\s*$/;
const FENCE = /^\s*```/;
const INLINE =
  /`([^`\n]+)`|\*\*(\S(?:.*?\S)?)\*\*|\*([^\s*](?:[^*]*[^\s*])?)\*|_([^\s_](?:[^_]*[^\s_])?)_|\[(\d+(?:\s*,\s*\d+)*)\](?!\()/gsu;
const WORD = /[\p{L}\p{N}]/u;

/** A mark inside a word, as in "file_name_2" or "2*3*4", is only a character. */
const insideWord = (text: string, from: number, to: number) =>
  WORD.test(text[from - 1] ?? "") || WORD.test(text[to] ?? "");

export function parseInline(text: string): Inline[] {
  const parts: Inline[] = [];
  let end = 0;
  for (const match of text.matchAll(INLINE)) {
    const [found, code, bold, star, line, numbers] = match;
    const italic = star ?? line;
    if (italic !== undefined && insideWord(text, match.index, match.index + found.length)) continue;
    if (match.index > end) parts.push({ kind: "text", text: text.slice(end, match.index) });
    if (code !== undefined) parts.push({ kind: "code", text: code });
    else if (bold !== undefined) parts.push({ kind: "bold", children: parseInline(bold) });
    else if (italic !== undefined) parts.push({ kind: "italic", children: parseInline(italic) });
    else for (const n of numbers?.split(",") ?? []) parts.push({ kind: "source", number: Number(n) });
    end = match.index + found.length;
  }
  if (end < text.length) parts.push({ kind: "text", text: text.slice(end) });
  return parts;
}

export function parseMarkdown(text: string): Block[] {
  const blocks: Block[] = [];
  let paragraph: string[] = [];
  /** The lists that are open, the outermost first, with how far each is indented. */
  let open: { indent: number; list: List }[] = [];
  /** The lines of code whose end has not come yet. */
  let code: string[] | null = null;
  const endParagraph = () => {
    if (paragraph.length) blocks.push({ kind: "paragraph", children: parseInline(paragraph.join("\n")) });
    paragraph = [];
  };

  const addItem = (indent: number, number: string | undefined, words: string) => {
    while (open.length > 1 && indent < (open.at(-1)?.indent ?? 0)) open.pop();
    const ordered = number !== undefined;
    const item: Item = { children: parseInline(words), lists: [] };
    const current = open.at(-1);
    const deeper = current && indent > current.indent + 1;
    if (current && !deeper && current.list.ordered === ordered) {
      current.list.items.push(item);
      return;
    }
    const list: List = { kind: "list", ordered, start: Number(number ?? 1), items: [item] };
    const parent = deeper ? current.list.items.at(-1) : undefined;
    if (parent) {
      parent.lists.push(list);
      open.push({ indent, list });
    } else {
      blocks.push(list);
      open = [{ indent, list }];
    }
  };

  for (const line of text.split(/\r?\n/)) {
    if (FENCE.test(line)) {
      if (code) blocks.push({ kind: "code", text: code.join("\n") });
      endParagraph();
      open = [];
      code = code ? null : [];
      continue;
    }
    if (code) {
      code.push(line);
      continue;
    }
    const heading = HEADING.exec(line);
    const item = RULE.test(line) ? null : ITEM.exec(line);
    if (item) {
      endParagraph();
      addItem(item[1]?.length ?? 0, item[2], item[3] ?? "");
    } else if (!line.trim() || RULE.test(line)) {
      endParagraph();
    } else if (heading) {
      endParagraph();
      open = [];
      blocks.push({ kind: "heading", children: parseInline(heading[1] ?? "") });
    } else {
      open = [];
      paragraph.push(line.trim());
    }
  }
  endParagraph();
  if (code?.length) blocks.push({ kind: "code", text: code.join("\n") });
  return blocks;
}

/** Hides marks whose other half has not been written yet. */
export function closeMarks(text: string): string {
  const whole = text.replace(/\[[\d,\s]*$/, "").replace(/\*+$/, "");
  const line = whole.slice(whole.lastIndexOf("\n") + 1);
  return (line.match(/\*\*/g)?.length ?? 0) % 2 === 1 ? `${whole}**` : whole;
}

/** For reading out and for places that know no Markdown. */
export const plainText = (text: string): string =>
  withoutSources(text)
    .replace(/^\s*```.*\n?/gm, "")
    .replace(/^\s{0,3}#{1,6}\s+/gm, "")
    .replace(/\*\*(?=\S)(.+?)\*\*/gs, "$1")
    .trim();

/** Numbers of sources mean nothing outside the conversation. In code they are none. */
export const withoutSources = (text: string): string =>
  text.replace(/```[\s\S]*?(?:```|$)|`[^`\n]+`|[ \t]*\[\d+(?:\s*,\s*\d+)*\](?!\()/g, (found) =>
    found.startsWith("`") ? found : "",
  );
