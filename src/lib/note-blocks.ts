import type { NoteBlock } from "@/types";

/**
 * The notes as they are edited: text and pictures in turn, with text at both
 * ends, so there is always a place to write. Keys stay while a block does.
 */
export type EditedBlock =
  | { key: string; kind: "text"; text: string }
  | { key: string; kind: "picture" };

export type Picture = Extract<NoteBlock, { kind: "picture" }>;

/** Null while a picture is being added. */
export type Pictures = Readonly<Record<string, Picture | null>>;

export interface Edited {
  blocks: EditedBlock[];
  pictures: Pictures;
}

let made = 0;
export const newKey = () => `note-${++made}`;
export const textBlock = (text = ""): EditedBlock => ({ key: newKey(), kind: "text", text });

export function toEdited(saved: NoteBlock[]): Edited {
  const pictures: Record<string, Picture> = {};
  const blocks: EditedBlock[] = [];
  for (const block of saved) {
    const last = blocks.at(-1);
    if (block.kind === "picture") {
      if (last?.kind !== "text") blocks.push(textBlock());
      const key = newKey();
      pictures[key] = block;
      blocks.push({ key, kind: "picture" });
    } else if (last?.kind === "text") last.text += `\n${block.text}`;
    else blocks.push(textBlock(block.text));
  }
  if (blocks.at(-1)?.kind !== "text") blocks.push(textBlock());
  return { blocks, pictures };
}

/** What to save: pictures still being added follow later, with the next save. */
export const toSaved = ({ blocks, pictures }: Edited): NoteBlock[] =>
  blocks.flatMap((block): NoteBlock[] => {
    if (block.kind === "text") return block.text.trim() ? [{ kind: "text", text: block.text }] : [];
    const picture = pictures[block.key];
    return picture ? [picture] : [];
  });

export const isEmpty = (blocks: EditedBlock[]) =>
  blocks.every((block) => block.kind === "text" && !block.text.trim());

export const notesText = (blocks: EditedBlock[]): string =>
  blocks
    .flatMap((block) => (block.kind === "text" && block.text.trim() ? [block.text.trim()] : []))
    .join("\n\n");

/** Puts a picture in the place of the selected text. */
export const withPicture = (
  blocks: EditedBlock[],
  at: { key: string; start: number; end: number },
  picture: string,
): { blocks: EditedBlock[]; after: string } => {
  const after = textBlock();
  return {
    after: after.key,
    blocks: blocks.flatMap((block): EditedBlock[] => {
      if (block.key !== at.key || block.kind !== "text") return [block];
      const { key, text } = block;
      // The picture is on a line of its own, so the breaks around it go.
      return [
        { key, kind: "text", text: text.slice(0, at.start).replace(/\n$/, "") },
        { key: picture, kind: "picture" },
        { ...after, text: text.slice(at.end).replace(/^\n/, "") } as EditedBlock,
      ];
    }),
  };
};

/** Joins the text around a picture. `caret` is where the picture was. */
export function withoutPicture(blocks: EditedBlock[], picture: string) {
  const index = blocks.findIndex((block) => block.key === picture);
  const before = blocks[index - 1];
  const after = blocks[index + 1];
  if (before?.kind !== "text" || after?.kind !== "text") return null;
  const between = before.text && after.text ? "\n" : "";
  return {
    blocks: [
      ...blocks.slice(0, index - 1),
      { ...before, text: before.text + between + after.text },
      ...blocks.slice(index + 2),
    ],
    caret: { key: before.key, start: before.text.length, end: before.text.length },
  };
}
