import { Ellipsis } from "lucide-react";
import { Highlight } from "@/components/highlight";
import { ActionMenu } from "@/components/ui/action-menu";
import { Button } from "@/components/ui/button";
import type { MenuGroups } from "@/components/ui/menu-items";
import { cn } from "@/lib/cn";
import { findRanges, matcher } from "@/lib/find";
import { ago } from "@/lib/format";
import { ROW, ROW_ACTION, ROW_BUTTON } from "@/lib/row-styles";
import { openNote, titleOf } from "@/stores/quick-notes";
import type { QuickNoteInfo } from "@/types";

interface NoteRowProps {
  note: QuickNoteInfo;
  query: string;
  current: boolean;
  menu: () => MenuGroups;
}

export function NoteRow({ note, query, current, menu }: NoteRowProps) {
  const { id, updatedAtMs, excerpt } = note;
  const title = titleOf(note);
  const pattern = matcher(query);
  return (
    <li data-note={id} className={cn(ROW, "items-start gap-1 rounded-control py-1.5 pr-1 pl-2", current && "bg-press hover:bg-press")}>
      <div className="min-w-0 flex-1">
        <button
          type="button"
          data-nav-item
          aria-current={current || undefined}
          onClick={() => openNote(id)}
          className={cn(ROW_BUTTON, "text-label", !note.title && "text-muted")}
        >
          <Highlight text={title} ranges={findRanges(title, pattern)} />
        </button>
        <p className="truncate text-caption text-muted">{ago(updatedAtMs)}</p>
        {excerpt && excerpt !== title && (
          <p className="mt-0.5 line-clamp-2 text-caption text-muted">
            <Highlight text={excerpt} ranges={findRanges(excerpt, pattern)} />
          </p>
        )}
      </div>
      <ActionMenu
        groups={menu}
        trigger={
          <Button variant="ghost" aria-label={`More actions for ${title}`} className={cn(ROW_ACTION, "px-0")}>
            <Ellipsis />
          </Button>
        }
      />
    </li>
  );
}
