import type { Inline } from "./markdown";

export interface TextPiece {
  text: string;
  bold?: boolean;
  italic?: boolean;
  code?: boolean;
}
export type Piece = TextPiece | { source: number };

/** An address, say, which must be able to break. */
const LONG_WORD = 24;
/** What ends a sentence, or closes something, right behind a source. */
const CLOSING = /^[\p{Pe}\p{Pf}.,;:!?…"'।]+/u;

const isText = (piece: Piece | undefined): piece is TextPiece => !!piece && "text" in piece;

function flat(parts: Inline[], marks: Omit<TextPiece, "text"> = {}): Piece[] {
  return parts.flatMap((part): Piece[] => {
    if (part.kind === "text") return [{ text: part.text, ...marks }];
    if (part.kind === "code") return [{ text: part.text, ...marks, code: true }];
    if (part.kind === "source") return [{ source: part.number }];
    return flat(part.children, { ...marks, [part.kind]: true });
  });
}

/** Takes the last word off the end of what is written, with the space behind it. */
function takeLastWord(written: Piece[]): TextPiece[] {
  const at = written.length - 1;
  const last = written[at];
  if (!isText(last)) return [];
  // The space between a bold word and its source is a piece of its own.
  if (last.text === " " && isText(written[at - 1])) {
    const word = takeLastWord(written.slice(0, at));
    const [first] = word;
    const before = written[at - 1];
    if (!first || !isText(before)) return [];
    written.splice(at - 1, 2, { ...before, text: before.text.slice(0, -first.text.length) });
    return [...word, last];
  }
  const word = /\S+ ?$/.exec(last.text)?.[0] ?? "";
  if (!word || word.length > LONG_WORD) return [];
  written[at] = { ...last, text: last.text.slice(0, -word.length) };
  return [{ ...last, text: word }];
}

/**
 * The pieces of a line. Those in a list of their own stay on one line: a
 * source with the word before it and the full stop after it.
 */
export function keepTogether(parts: Inline[]): (Piece | Piece[])[] {
  const pieces = flat(parts);
  const done: (Piece | Piece[])[] = [];
  let written: Piece[] = [];
  for (let at = 0; at < pieces.length; at++) {
    const piece = pieces[at];
    if (!piece) continue;
    if (isText(piece)) {
      written.push(piece);
      continue;
    }
    const together: Piece[] = [...takeLastWord(written), piece];
    for (let next = pieces[at + 1]; next && !isText(next); next = pieces[at + 1]) {
      together.push(next);
      at += 1;
    }
    const after = pieces[at + 1];
    const closing = isText(after) ? (CLOSING.exec(after.text)?.[0] ?? "") : "";
    if (isText(after) && closing) {
      together.push({ ...after, text: closing });
      pieces[at + 1] = { ...after, text: after.text.slice(closing.length) };
    }
    done.push(...written, together);
    written = [];
  }
  return [...done, ...written].filter((piece) => Array.isArray(piece) || !isText(piece) || piece.text !== "");
}
