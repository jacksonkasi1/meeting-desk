import { startOfDay } from "@/lib/format";
import type { ConversationInfo } from "@/types";

const DAY = 86_400_000;

function groupOf(ms: number, now: number): string {
  const days = Math.round((startOfDay(now) - startOfDay(ms)) / DAY);
  if (days <= 0) return "Today";
  if (days === 1) return "Yesterday";
  if (days <= 7) return "Last 7 days";
  if (days <= 30) return "Last 30 days";
  return "Earlier";
}

/** Conversations whose title has the words, under headings by age, newest first. */
export function groupConversations(all: ConversationInfo[], search: string, now = Date.now()) {
  const wanted = search.trim().toLowerCase();
  const groups: { name: string; items: ConversationInfo[] }[] = [];
  for (const item of all.toSorted((a, b) => b.updatedAtMs - a.updatedAtMs)) {
    if (!item.title.toLowerCase().includes(wanted)) continue;
    const name = groupOf(item.updatedAtMs, now);
    const last = groups.at(-1);
    if (last?.name === name) last.items.push(item);
    else groups.push({ name, items: [item] });
  }
  return groups;
}
