import type { Summary } from "@/types";

const list = (title: string, items: string[]) =>
  items.length > 0 ? [`${title}\n${items.map((item) => `- ${item}`).join("\n")}`] : [];

/** The summary as plain text, for an email or a note. */
export function formatSummary(title: string, summary: Summary): string {
  const { overview, keyPoints, decisions, actions } = summary;
  const toDos = actions.map(({ text, owner }) => (owner ? `${text} (${owner})` : text));
  return [
    title,
    ...(overview.trim() ? [overview.trim()] : []),
    ...list("Key points", keyPoints),
    ...list("Decisions", decisions),
    ...list("To-dos", toDos),
  ].join("\n\n");
}
