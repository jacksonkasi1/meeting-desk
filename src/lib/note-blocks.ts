/** The notes as docs/notes.md lists them: nodes of the editor, as plain data. */
export interface NoteMark {
  type: string;
  attrs?: Record<string, unknown>;
}

export interface NoteNode {
  type: string;
  attrs?: Record<string, unknown>;
  content?: NoteNode[];
  marks?: NoteMark[];
  text?: string;
}

/** What is kept of each kind. The editor knows more than the store takes. */
const KEPT: Record<string, string[]> = {
  heading: ["level"],
  orderedList: ["start"],
  taskItem: ["checked"],
  picture: ["id", "width", "height"],
  file: ["id", "name", "bytes"],
  link: ["href"],
};

function cleaned<T extends NoteNode | NoteMark>({ attrs, ...rest }: T): T {
  const kept = (KEPT[rest.type] ?? []).flatMap((name) =>
    attrs && name in attrs ? [[name, attrs[name]] as const] : [],
  );
  return (kept.length > 0 ? { ...rest, attrs: Object.fromEntries(kept) } : rest) as T;
}

function cleanNode(node: NoteNode): NoteNode {
  const next = cleaned(node);
  if (next.marks) next.marks = next.marks.map(cleaned);
  if (next.content) next.content = next.content.map(cleanNode);
  return next;
}

/** The blocks of a saved document. */
export const toBlocks = (doc: unknown): NoteNode[] => (doc as NoteNode | null | undefined)?.content ?? [];

const isBlank = ({ type, content }: NoteNode) => type === "paragraph" && !content?.length;

/** Shows nothing at all: neither words nor a picture, a list or a line. */
export const isEmpty = (blocks: NoteNode[]) => blocks.every(isBlank);

/** What to save. Null when nothing was written. Empty lines at the end are only there to write on. */
export function toDoc(blocks: NoteNode[]): NoteNode | null {
  const written = blocks.slice(0, blocks.findLastIndex((block) => !isBlank(block)) + 1);
  return written.length > 0 ? { type: "doc", content: written.map(cleanNode) } : null;
}

const words = (node: NoteNode): string =>
  node.type === "hardBreak" ? "\n" : (node.text ?? node.content?.map(words).join("") ?? "");

const indented = (text: string, by: string) => text.replaceAll("\n", `\n${by}`);

function itemMark(list: NoteNode, item: NoteNode, index: number): string {
  if (list.type === "orderedList") return `${Number(list.attrs?.start ?? 1) + index}. `;
  if (item.type === "taskItem") return item.attrs?.checked ? "[x] " : "[ ] ";
  return "- ";
}

function blockText(node: NoteNode): string {
  const inner = node.content ?? [];
  switch (node.type) {
    case "bulletList":
    case "orderedList":
    case "taskList":
      return inner
        .map((item, index) => {
          const mark = itemMark(node, item, index);
          return mark + indented((item.content ?? []).map(blockText).filter(Boolean).join("\n"), "  ");
        })
        .join("\n");
    case "blockquote":
      return notesText(inner);
    case "file":
      return String(node.attrs?.name ?? "");
    default:
      return words(node).trim();
  }
}

/** The notes as plain text, for copying. */
export const notesText = (blocks: NoteNode[]): string =>
  blocks.map(blockText).filter(Boolean).join("\n\n");
