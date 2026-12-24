import { useState } from "react";
import { ContextMenu } from "@/components/ui/context-menu";
import { SearchInput } from "@/components/ui/search-input";
import { onArrowKeys } from "@/hooks/use-arrow-keys";
import { cn } from "@/lib/cn";
import { useAssistant } from "@/stores/assistant";
import { groupConversations } from "./conversation-groups";
import { conversationActions, ConversationRow, type Doing } from "./conversation-row";

/** Earlier conversations, to go back to one. */
export function ConversationList({ className }: { className?: string }) {
  const [search, setSearch] = useState("");
  const conversations = useAssistant((s) => s.conversations) ?? [];
  const current = useAssistant((s) => s.conversation?.info.id);
  const [doing, setDoing] = useState<{ id: string; what: Doing } | null>(null);
  const groups = groupConversations(conversations, search);
  const groupsFor = (target: HTMLElement) => {
    const row = target.closest<HTMLElement>("[data-conversation-id]");
    const info = conversations.find(({ id }) => id === row?.dataset.conversationId);
    return info ? conversationActions(info, (what) => setDoing({ id: info.id, what })) : null;
  };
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
        className="min-h-0 flex-1 overflow-y-auto px-2 pt-1 pb-4"
      >
        <ContextMenu label="Conversation" groupsFor={groupsFor} className="flex flex-col gap-4">
          {groups.map(({ name, items }) => (
            <div key={name}>
              <h3 className="px-2 pb-1 text-caption text-muted">{name}</h3>
              <ul>
                {items.map((info) => (
                  <ConversationRow
                    key={info.id}
                    info={info}
                    current={info.id === current}
                    doing={doing?.id === info.id ? doing.what : null}
                    setDoing={(what) => setDoing(what && { id: info.id, what })}
                  />
                ))}
              </ul>
            </div>
          ))}
          {groups.length === 0 && (
            <p className="px-2 py-1 text-label text-muted">
              {conversations.length ? "No match" : "No conversations yet"}
            </p>
          )}
        </ContextMenu>
      </nav>
    </div>
  );
}
