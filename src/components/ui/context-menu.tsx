import { ContextMenu as Context } from "radix-ui";
import { type ReactNode, useRef } from "react";
import { useMenuChoice } from "@/hooks/use-menu-choice";
import { cn } from "@/lib/cn";
import { type MenuGroups, MenuItems } from "./menu-items";
import { MENU } from "./menu-styles";

interface ContextMenuProps {
  label: string;
  /** The same actions as the "…" menu of what was clicked, or null for the Mac's own menu. */
  groupsFor: (target: HTMLElement) => MenuGroups | null;
  className?: string;
  children: ReactNode;
}

/** The menu of a right-click, once for a whole list. */
export function ContextMenu({ label, groupsFor, className, children }: ContextMenuProps) {
  const { onChoose, onCloseAutoFocus } = useMenuChoice();
  const groups = useRef<MenuGroups>([]);
  return (
    <Context.Root>
      <Context.Trigger asChild>
        <div className={className}>
          <div
            className="contents"
            onContextMenu={(event) => {
              const found = ownMenu(event.target as HTMLElement) ? null : groupsFor(event.target as HTMLElement);
              if (found) groups.current = found;
              else event.stopPropagation();
            }}
          >
            {children}
          </div>
        </div>
      </Context.Trigger>
      <Context.Portal>
        <Context.Content
          aria-label={label}
          collisionPadding={8}
          onCloseAutoFocus={onCloseAutoFocus}
          className={cn(MENU, "max-h-(--radix-context-menu-content-available-height)")}
        >
          <MenuItems groups={() => groups.current} parts={Context} onChoose={onChoose} />
        </Context.Content>
      </Context.Portal>
    </Context.Root>
  );
}

/** Fields and selected text keep the Mac's menu, with Copy, Look Up and Translate. */
const ownMenu = (target: HTMLElement) =>
  target.closest("input, textarea, [contenteditable=true]") !== null ||
  (getSelection()?.toString().trim() ?? "") !== "";
