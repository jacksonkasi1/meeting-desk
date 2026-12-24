import { useState } from "react";
import { SearchInput } from "@/components/ui/search-input";
import { onArrowKeys } from "@/hooks/use-arrow-keys";
import { cn } from "@/lib/cn";
import { useAssistant } from "@/stores/assistant";
import { groupConversations } from "./conversation-groups";
import { ConversationRow } from "./conversation-row";

/** Earlier conversations, to go back to one. */
export function ConversationList({ className }: { className?: string }) {
  const [search, setSearch] = useState("");
  const conversations = useAssistant((s) => s.conversations) ?? [];
  const current = useAssistant((s) => s.conversation?.info.id);
  const groups = groupConversations(conversations, search);
  return (
    <div className={cn("flex flex-col", className)}>
      <div className="shrink-0 p-2">
        <SearchInput
          label="Search conversations"
          placeholder="Search"
          value={search}
          onChange={setSearch}
        />
      </div>
      <nav
        aria-label="Conversations"
        onKeyDown={onArrowKeys}
        className="min-h-0 flex-1 space-y-4 overflow-y-auto px-2 pt-1 pb-4"
      >
        {groups.map(({ name, items }) => (
          <div key={name}>
            <h3 className="px-2 pb-1 text-caption text-muted">{name}</h3>
            <ul>
              {items.map((info) => (
                <ConversationRow key={info.id} info={info} current={info.id === current} />
              ))}
            </ul>
          </div>
        ))}
        {groups.length === 0 && (
          <p className="px-2 py-1 text-label text-muted">
            {conversations.length ? "No match" : "No conversations yet"}
          </p>
        )}
      </nav>
    </div>
  );
}
