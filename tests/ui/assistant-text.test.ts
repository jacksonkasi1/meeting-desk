import { expect, it } from "vitest";
import { changedLines, summaryChanges } from "@/features/assistant/changes/summary-diff";
import { groupConversations } from "@/features/assistant/conversation-groups";
import { keepTogether, type Piece } from "@/features/assistant/keep-together";
import { closeMarks, parseInline, parseMarkdown, plainText, withoutSources } from "@/features/assistant/markdown";
import { panelSpace } from "@/features/assistant/use-panel-space";

const text = (value: string) => ({ kind: "text", text: value });

it("reads paragraphs, headings and lists", () => {
  expect(parseMarkdown("## To do\nFirst line\nsecond line\n\n1. One\n2. Two\n\n---\n* A\n* B")).toEqual([
    { kind: "heading", children: [text("To do")] },
    { kind: "paragraph", children: [text("First line\nsecond line")] },
    { kind: "list", ordered: true, start: 1, items: [{ children: [text("One")], lists: [] }, { children: [text("Two")], lists: [] }] },
    { kind: "list", ordered: false, start: 1, items: [{ children: [text("A")], lists: [] }, { children: [text("B")], lists: [] }] },
  ]);
});

it("keeps a list inside a list in its place", () => {
  const [list] = parseMarkdown("- A\n  - A1\n  - A2\n- B");
  expect(list).toMatchObject({ items: [{ lists: [{ items: [{}, {}] }] }, { lists: [] }] });
  // Numbers go on after the points under one of them.
  expect(parseMarkdown("1. A\n   - A1\n2. B")).toHaveLength(1);
});

it("reads bold, italic and sources, and nothing inside words", () => {
  expect(parseInline("**Yes** and *no* [2, 3]")).toEqual([
    { kind: "bold", children: [text("Yes")] },
    text(" and "),
    { kind: "italic", children: [text("no")] },
    text(" "),
    { kind: "source", number: 2 },
    { kind: "source", number: 3 },
  ]);
  for (const plain of ["my_file_name", "2*3*4", "a * b * c", "<b>no</b>", "[1](https://x.example)"]) {
    expect(parseInline(plain)).toEqual([text(plain)]);
  }
  expect(parseInline("**தமிழ்**")).toEqual([{ kind: "bold", children: [text("தமிழ்")] }]);
});

it("shows code as it is", () => {
  expect(parseMarkdown("Try:\n```js\nconst a = b[0];\n\n- **x**\n```\nDone `c[1]`")).toEqual([
    { kind: "paragraph", children: [text("Try:")] },
    { kind: "code", text: "const a = b[0];\n\n- **x**" },
    { kind: "paragraph", children: [text("Done "), { kind: "code", text: "c[1]" }] },
  ]);
  // Still being written.
  expect(parseMarkdown("```\na[0]")).toEqual([{ kind: "code", text: "a[0]" }]);
  expect(withoutSources("So [1]:\n```\na[0]\n```\nand `b[2]` [3]")).toBe("So:\n```\na[0]\n```\nand `b[2]`");
  expect(plainText("```js\na[0]\n```")).toBe("a[0]");
});

it("does not show half a mark while text is written", () => {
  expect(closeMarks("One\n- **Start the")).toBe("One\n- **Start the**");
  expect(closeMarks("Agreed [1")).toBe("Agreed ");
  expect(closeMarks("Agreed **")).toBe("Agreed ");
});

it("leaves marks and numbers out where they mean nothing", () => {
  expect(withoutSources("Agreed [1]. Then [2, 3] more [4](x)")).toBe("Agreed. Then more [4](x)");
  expect(plainText("## Title\n**Yes** [1]")).toBe("Title\nYes");
});

it("pairs a changed line with what it was", () => {
  expect(changedLines(["Send the draft today", "Keep"], ["Keep", "Send the final draft today", "Call them"])).toEqual([
    { before: "Send the draft today", after: "Send the final draft today" },
    { before: "", after: "Call them" },
  ]);
  expect(changedLines(["One", "Two"], ["Two"])).toEqual([{ before: "One", after: "" }]);
  // A translation has no word in common, but the same places.
  expect(changedLines(["Good", "Bad"], ["நல்லது", "கெட்டது"])).toEqual([
    { before: "Good", after: "நல்லது" },
    { before: "Bad", after: "கெட்டது" },
  ]);
});

it("names only the parts of a summary that differ", () => {
  const before = { overview: "Same", keyPoints: ["A"], decisions: [], actions: [{ text: "Call", owner: null }] };
  const after = { ...before, actions: [{ text: "Call", owner: "Meera" }] };
  expect(summaryChanges(before, after)).toEqual([
    { title: "To-dos", lines: [{ before: "Call", after: "Call (Meera)" }] },
  ]);
});

it("groups conversations by age", () => {
  const now = new Date(2026, 5, 15, 12).getTime();
  const info = (title: string, days: number) => ({ id: title, title, scope: { kind: "all" as const }, updatedAtMs: now - days * 86_400_000 });
  const all = [info("Old", 60), info("New", 0), info("Before", 1), info("Week", 5), info("Month", 20)];
  expect(groupConversations(all, "", now).map((g) => g.name)).toEqual(["Today", "Yesterday", "Last 7 days", "Last 30 days", "Earlier"]);
  expect(groupConversations(all, " NE", now).flatMap((g) => g.items.map((i) => i.title))).toEqual(["New"]);
});

it("always leaves the page beside it enough room, and shrinks the sidebar for that", () => {
  for (const width of [900, 1000, 1084, 1280, 1600]) {
    for (const collapsed of [false, true]) {
      const { rail, max } = panelSpace(width, collapsed);
      expect(width - (rail ? 44 : 224) - max).toBeGreaterThanOrEqual(420);
    }
  }
  expect(panelSpace(900, false).rail).toBe(true);
  expect(panelSpace(1280, false)).toEqual({ rail: false, max: 536 });
  expect(panelSpace(1280, true).rail).toBe(true);
});

/** Each part of a line; what may not be broken apart is in brackets. */
const runs = (text: string) => {
  const say = (piece: Piece) => ("source" in piece ? `#${piece.source}` : piece.text);
  return keepTogether(parseInline(text)).map((run) => (Array.isArray(run) ? `<${run.map(say).join("")}>` : say(run)));
};

it("keeps a source with the word before it and the full stop after it", () => {
  expect(runs("It ends with a final check-in [1].")).toEqual(["It ends with a final ", "<check-in #1.>"]);
  expect(runs("Two said so [1][2], and left.")).toEqual(["Two said ", "<so #1#2,>", " and left."]);
  expect(runs("**It is signed** [3]. Then")).toEqual(["It is ", "<signed #3.>", " Then"]);
  expect(runs("(as Priya said [4])")).toEqual(["(as Priya ", "<said #4)>"]);
  expect(runs("[1] No word before")).toEqual(["<#1>", " No word before"]);
  // An address must be able to break.
  expect(runs("https://intranet.example/policies/2026 [1].")).toEqual(["https://intranet.example/policies/2026 ", "<#1.>"]);
});
