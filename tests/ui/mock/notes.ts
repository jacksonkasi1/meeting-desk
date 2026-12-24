import type { NoteNode } from "@/lib/note-blocks";
import type { NoteFile } from "@/types";

export const PICTURE = { kind: "picture", id: "p-chart", width: 640, height: 360 } as const;
export const FILE = { kind: "document", id: "f-audit", name: "Audit report 2026.pdf", bytes: 2_400_000 } as const;

const chart = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 640 360"><rect width="640" height="360" fill="#fff"/><g fill="#0f766e"><rect x="80" y="180" width="80" height="120"/><rect x="200" y="120" width="80" height="180"/><rect x="320" y="150" width="80" height="150"/><rect x="440" y="70" width="80" height="230"/></g><path d="M60 300h500" stroke="#66635c" stroke-width="3"/></svg>`;
export const PICTURE_URL = `data:image/svg+xml;base64,${btoa(chart)}`;

/** The node that shows what was added. */
export const nodeOf = ({ kind, ...attrs }: NoteFile): NoteNode => ({
  type: kind === "picture" ? "picture" : "file",
  attrs,
});

const words = (text: string, ...marks: string[]): NoteNode => ({
  type: "text",
  text,
  ...(marks.length > 0 && { marks: marks.map((type) => ({ type })) }),
});
export const line = (...content: (string | NoteNode)[]): NoteNode => ({
  type: "paragraph",
  content: content.map((part) => (typeof part === "string" ? words(part) : part)),
});
const heading = (level: number, text: string): NoteNode => ({ type: "heading", attrs: { level }, content: [words(text)] });
const item = (...content: NoteNode[]): NoteNode => ({ type: "listItem", content });
const task = (checked: boolean, text: string): NoteNode => ({ type: "taskItem", attrs: { checked }, content: [line(text)] });
const link = (href: string): NoteNode => ({ type: "text", text: href, marks: [{ type: "link", attrs: { href } }] });

export const makeNotes = (): NoteNode => ({
  type: "doc",
  content: [
    line("Ask Karthik about the ", words("retention clause", "bold"), " before ", words("Friday", "underline"), "."),
    heading(2, "Key points"),
    {
      type: "bulletList",
      content: [
        item(line("Vendor three still owes the audit report"), {
          type: "bulletList",
          content: [item(line("Asked twice, last on ", words("12 March", "italic")))],
        }),
        item(line("Policy: ", link("https://intranet.example/policies/retention?year=2026"))),
      ],
    },
    heading(3, "To do"),
    {
      type: "taskList",
      content: [task(true, "Send the draft contract"), task(false, "Book the follow-up with legal")],
    },
    line("நாளை மீண்டும் பேசலாம்."),
    nodeOf(PICTURE),
    line("Their chart from slide 12. The March number looks wrong."),
    nodeOf(FILE),
    { type: "blockquote", content: [line("We will not sign before the audit is done.")] },
  ],
});
