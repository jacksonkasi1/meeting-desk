export type DiffPart = {
  kind: "same" | "added" | "removed";
  text: string;
};

/**
 * Word-preserving LCS diff for highlighting added, removed, and corrected text
 * in transcript version previews.
 */
export function diffWords(before: string, after: string): DiffPart[] {
  if (before === after) return before ? [{ kind: "same", text: before }] : [];
  const a = tokenize(before);
  const b = tokenize(after);

  // Guard against extreme passage lengths with a clean fallback.
  if (a.length * b.length > 25_000) {
    return [
      ...(before ? [{ kind: "removed" as const, text: before }] : []),
      ...(after ? [{ kind: "added" as const, text: after }] : []),
    ];
  }

  const rows = a.length + 1;
  const cols = b.length + 1;
  const dp = new Int32Array(rows * cols);
  const at = (r: number, c: number) => dp[r * cols + c] ?? 0;
  for (let i = a.length - 1; i >= 0; i--) {
    for (let j = b.length - 1; j >= 0; j--) {
      dp[i * cols + j] =
        a[i] === b[j]
          ? at(i + 1, j + 1) + 1
          : Math.max(at(i + 1, j), at(i, j + 1));
    }
  }

  const raw: DiffPart[] = [];
  let i = 0;
  let j = 0;
  while (i < a.length && j < b.length) {
    const left = a[i] ?? "";
    const right = b[j] ?? "";
    if (left === right) {
      pushPart(raw, "same", left);
      i++;
      j++;
    } else if (at(i + 1, j) >= at(i, j + 1)) {
      pushPart(raw, "removed", left);
      i++;
    } else {
      pushPart(raw, "added", right);
      j++;
    }
  }
  while (i < a.length) pushPart(raw, "removed", a[i++] ?? "");
  while (j < b.length) pushPart(raw, "added", b[j++] ?? "");
  return raw;
}

function tokenize(text: string): string[] {
  return text.match(/\s+|[^\s]+/g) ?? [];
}

function pushPart(parts: DiffPart[], kind: DiffPart["kind"], text: string) {
  const last = parts.at(-1);
  if (last && last.kind === kind) last.text += text;
  else parts.push({ kind, text });
}
