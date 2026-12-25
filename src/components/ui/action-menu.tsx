import { DropdownMenu as Dropdown } from "radix-ui";
import type { ReactNode } from "react";
import { useMenuChoice } from "@/hooks/use-menu-choice";
import { cn } from "@/lib/cn";
import { type MenuGroups, MenuItems } from "./menu-items";
import { MENU } from "./menu-styles";

interface ActionMenuProps {
  trigger: ReactNode;
  /** Asked for when the menu opens. */
  groups: () => MenuGroups;
  align?: "start" | "end";
  /** Above its button, for one at the lower edge. */
  side?: "top" | "bottom";
}

/** The "…" menu of a thing. */
export function ActionMenu({ trigger, groups, align = "end", side }: ActionMenuProps) {
  const { onChoose, onCloseAutoFocus } = useMenuChoice();
  return (
    <Dropdown.Root>
      <Dropdown.Trigger asChild>{trigger}</Dropdown.Trigger>
      <Dropdown.Portal>
        <Dropdown.Content
          align={align}
          side={side}
          sideOffset={4}
          collisionPadding={8}
          onCloseAutoFocus={onCloseAutoFocus}
          className={cn(MENU, "max-h-(--radix-dropdown-menu-content-available-height)")}
        >
          <MenuItems groups={groups} parts={Dropdown} onChoose={onChoose} />
        </Dropdown.Content>
      </Dropdown.Portal>
    </Dropdown.Root>
  );
}
