import type { NoteBlock } from "@/types";

export const PICTURE = { kind: "picture", id: "p-chart", width: 640, height: 360 } as const;

const chart = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 640 360"><rect width="640" height="360" fill="#fff"/><g fill="#0f766e"><rect x="80" y="180" width="80" height="120"/><rect x="200" y="120" width="80" height="180"/><rect x="320" y="150" width="80" height="150"/><rect x="440" y="70" width="80" height="230"/></g><path d="M60 300h500" stroke="#66635c" stroke-width="3"/></svg>`;
export const PICTURE_URL = `data:image/svg+xml;base64,${btoa(chart)}`;

export const makeNotes = (): NoteBlock[] => [
  {
    kind: "text",
    text: "Ask Karthik about the retention clause before Friday.\n\n- Vendor three still owes the audit report\n- Policy: https://intranet.example/policies/retention?year=2026\n\nநாளை மீண்டும் பேசலாம்.",
  },
  PICTURE,
  { kind: "text", text: "Their chart from slide 12. The March number looks wrong." },
];
