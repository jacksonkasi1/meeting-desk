import { AudioLines, Check, Folder, Layers, type LucideIcon, Search } from "lucide-react";
import { type KeyboardEvent, type ReactNode, useState } from "react";
import { Checkbox } from "@/components/ui/checkbox";
import { onArrowKeys } from "@/hooks/use-arrow-keys";
import { date } from "@/lib/format";
import { useAssistant } from "@/stores/assistant";
import type { Look } from "@/stores/assistant-state";
import { useFolders } from "@/stores/folders";
import { useLibrary } from "@/stores/library";
import type { AssistantScope } from "@/types";

interface ScopeListProps {
  scope: AssistantScope;
  seen: Look | null;
  onDone: () => void;
}

const ITEM =
  "flex min-h-8 w-full items-center gap-2.5 rounded-control px-2.5 py-1 text-left text-label transition-colors hover:bg-hover focus-visible:-outline-offset-2";

/** Everything, a folder, or meetings that are ticked. */
export function ScopeList({ scope, seen, onDone }: ScopeListProps) {
  const [filter, setFilter] = useState("");
  const meetings = useLibrary((s) => s.meetings) ?? [];
  const folders = useFolders((s) => s.folders) ?? [];
  const wanted = filter.trim().toLowerCase();
  const matches = (name: string) => name.toLowerCase().includes(wanted);
  const ticked = scope.kind === "meetings" ? scope.ids : [];
  const seenId = seen?.focus.meetingId;

  const set = (next: AssistantScope) => useAssistant.setState({ scope: next });
  const choose = (next: AssistantScope) => {
    set(next);
    onDone();
  };
  const tick = (id: string, on: boolean) => {
    const ids = on ? [...ticked, id] : ticked.filter((other) => other !== id);
    set(ids.length > 0 ? { kind: "meetings", ids } : { kind: "all" });
  };
  const shownFolders = folders.filter((f) => f.meetingCount > 0 && matches(f.name));
  const shownMeetings = meetings.filter((m) => m.status !== "recording" && matches(m.title));

  /** Return takes the first one found. */
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key !== "Enter" || !wanted || event.nativeEvent.isComposing) return;
    event.preventDefault();
    const [folder] = shownFolders;
    const [meeting] = shownMeetings;
    if (folder) choose({ kind: "folder", id: folder.id });
    else if (meeting) choose({ kind: "meetings", ids: [meeting.id] });
  };

  return (
    <>
      <div className="flex shrink-0 items-center gap-2 border-b border-line px-3">
        <Search aria-hidden className="size-4 shrink-0 text-muted" />
        <input
          autoFocus
          role="searchbox"
          aria-label="Find a meeting or folder"
          placeholder="Find a meeting or folder"
          value={filter}
          onChange={(event) => setFilter(event.target.value)}
          onKeyDown={onKeyDown}
          className="h-9 w-full bg-transparent text-label outline-none placeholder:text-muted"
        />
      </div>
      <div onKeyDown={onArrowKeys} className="min-h-0 flex-1 overflow-y-auto p-1">
        {!wanted && (
          <Choice icon={Layers} on={scope.kind === "all"} onClick={() => choose({ kind: "all" })}>
            All meetings
          </Choice>
        )}
        {!wanted && seenId && (
          <Choice
            icon={AudioLines}
            on={ticked.length === 1 && ticked[0] === seenId}
            onClick={() => choose({ kind: "meetings", ids: [seenId] })}
          >
            This meeting
          </Choice>
        )}
        {shownFolders.map(({ id, name }) => (
          <Choice
            key={id}
            icon={Folder}
            on={scope.kind === "folder" && scope.id === id}
            onClick={() => choose({ kind: "folder", id })}
          >
            {name}
          </Choice>
        ))}
        {shownMeetings.length > 0 && (
          <p className="px-2.5 pt-2.5 pb-1 text-caption text-muted">{wanted ? "Meetings" : "Or choose meetings"}</p>
        )}
        {shownMeetings.map(({ id, title, createdAtMs }) => (
          <label key={id} className={ITEM}>
            <Checkbox checked={ticked.includes(id)} onChange={(on) => tick(id, on)} label={title} />
            <span className="min-w-0 flex-1 truncate">{title}</span>
            <span className="text-caption text-muted">{date(createdAtMs)}</span>
          </label>
        ))}
        {wanted && shownFolders.length + shownMeetings.length === 0 && (
          <p className="px-2.5 py-2 text-label text-muted">No match</p>
        )}
      </div>
    </>
  );
}

interface ChoiceProps {
  icon: LucideIcon;
  on: boolean;
  onClick: () => void;
  children: ReactNode;
}

function Choice({ icon: Icon, on, onClick, children }: ChoiceProps) {
  return (
    <button type="button" data-nav-item aria-pressed={on} onClick={onClick} className={ITEM}>
      <Icon aria-hidden strokeWidth={1.75} className="size-4 shrink-0 text-muted" />
      <span className="min-w-0 flex-1 truncate">{children}</span>
      {on && <Check aria-hidden className="size-4 shrink-0 text-accent-text" />}
    </button>
  );
}
