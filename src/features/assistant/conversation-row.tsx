import { ArrowUpRight, Pencil, Trash2 } from "lucide-react";
import { type KeyboardEvent, useState } from "react";
import { Confirm } from "@/components/ui/confirm";
import { IconButton } from "@/components/ui/icon-button";
import { Input } from "@/components/ui/input";
import type { MenuGroups } from "@/components/ui/menu-items";
import { cn } from "@/lib/cn";
import { deleteConversation, openConversation, renameConversation } from "@/stores/assistant-talk";
import type { ConversationInfo } from "@/types";

const TOOL = "size-6 [&_svg]:size-3.5";

export type Doing = "rename" | "delete";

/** The same for the right-click menu and the buttons in the row. */
export const conversationActions = (info: ConversationInfo, start: (doing: Doing) => void): MenuGroups => [
  [
    { id: "open", label: "Open", icon: <ArrowUpRight />, shortcut: "Return", run: () => void openConversation(info.id) },
    { id: "rename", label: "Rename", icon: <Pencil />, run: () => start("rename") },
  ],
  [{ id: "delete", label: "Delete…", icon: <Trash2 />, danger: true, run: () => start("delete") }],
];

interface ConversationRowProps {
  info: ConversationInfo;
  current: boolean;
  doing: Doing | null;
  setDoing: (doing: Doing | null) => void;
}

export function ConversationRow({ info, current, doing, setDoing }: ConversationRowProps) {
  const [back, setBack] = useState(false);
  const done = (keyboard: boolean) => {
    setBack(keyboard);
    setDoing(null);
  };
  if (doing === "rename") return <Rename info={info} onDone={done} />;
  return (
    <li
      data-conversation-id={info.id}
      className={cn(
        "group/row relative flex h-8 items-center rounded-control pr-1 transition-colors",
        current ? "bg-press" : "hover:bg-hover",
      )}
    >
      <button
        type="button"
        data-nav-item
        // Gives the keyboard back after a name was changed or kept.
        autoFocus={back}
        aria-current={current ? "true" : undefined}
        onClick={() => void openConversation(info.id)}
        className="h-full min-w-0 flex-1 truncate rounded-control px-2 text-left text-label focus-visible:-outline-offset-2"
      >
        {info.title}
      </button>
      <span className="flex w-0 overflow-hidden opacity-0 group-focus-within/row:w-auto group-focus-within/row:opacity-100 group-hover/row:w-auto group-hover/row:opacity-100">
        <IconButton label={`Rename ${info.title}`} hint="Rename" className={TOOL} onClick={() => setDoing("rename")}>
          <Pencil />
        </IconButton>
        <IconButton label={`Delete ${info.title}`} hint="Delete" className={TOOL} onClick={() => setDoing("delete")}>
          <Trash2 />
        </IconButton>
      </span>
      {doing === "delete" && (
        <Confirm
          title={`Delete “${info.title}”?`}
          confirmLabel="Delete Conversation"
          onConfirm={() => deleteConversation(info.id)}
          onClose={() => setDoing(null)}
        >
          <p>The questions and answers are deleted. Your meetings stay. You can't undo this.</p>
        </Confirm>
      )}
    </li>
  );
}

interface DoingProps {
  info: ConversationInfo;
  /** With whether the row gets the keyboard back. */
  onDone: (keyboard: boolean) => void;
}

function Rename({ info, onDone }: DoingProps) {
  const [title, setTitle] = useState(info.title);
  const finish = (keyboard: boolean) => {
    onDone(keyboard);
    if (title.trim() && title.trim() !== info.title) void renameConversation(info.id, title.trim());
  };
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.nativeEvent.isComposing) return;
    if (event.key !== "Enter" && event.key !== "Escape") return;
    // Return would go on to press the row, which has the keyboard by then.
    event.preventDefault();
    if (event.key === "Enter") finish(true);
    else onDone(true);
  };
  return (
    <li>
      <Input
        autoFocus
        aria-label="Name of the conversation"
        value={title}
        onFocus={(event) => event.target.select()}
        onChange={(event) => setTitle(event.target.value)}
        onKeyDown={onKeyDown}
        onBlur={() => document.hasFocus() && finish(false)}
        className="h-8 px-2 text-label"
      />
    </li>
  );
}
