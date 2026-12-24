import type { DropdownMenu } from "radix-ui";
import type { ReactNode } from "react";
import { cn } from "@/lib/cn";
import { MENU, MENU_ITEM, MENU_LINE } from "./menu-styles";

export interface MenuAction {
  id: string;
  label: string;
  icon?: ReactNode;
  shortcut?: string;
  danger?: boolean;
  disabled?: boolean;
  run?: () => void;
  /** Opens beside this item instead of running something. */
  more?: MenuGroups;
}

/** What can be done with a thing, in groups with a line between them. */
export type MenuGroups = (MenuAction | false | null | undefined)[][];

export type Parts = Pick<typeof DropdownMenu, "Item" | "Separator" | "Sub" | "SubTrigger" | "SubContent" | "Portal">;

interface ItemsProps {
  parts: Parts;
  groups: MenuGroups;
  onChoose: (run: (() => void) | undefined) => void;
}

function Items({ parts: P, groups, onChoose }: ItemsProps) {
  const filled = groups.map((group) => group.filter((action) => !!action)).filter((g) => g.length > 0);
  return filled.map((group, index) => (
    <div key={group[0]?.id} role="none">
      {index > 0 && <P.Separator className={MENU_LINE} />}
      {group.map(({ id, label, icon, shortcut, danger, disabled, run, more }) => {
        const look = cn(MENU_ITEM, danger ? "text-danger-text" : "[&_svg]:text-muted");
        const words = (
          <>
            {icon}
            <span className="min-w-0 truncate">{label}</span>
            {(shortcut || more) && (
              <span aria-hidden className="ml-auto pl-4 text-caption text-muted">
                {more ? "›" : shortcut}
              </span>
            )}
          </>
        );
        if (!more) {
          return (
            <P.Item key={id} disabled={disabled} onSelect={() => onChoose(run)} className={look}>
              {words}
            </P.Item>
          );
        }
        return (
          <P.Sub key={id}>
            <P.SubTrigger disabled={disabled} className={cn(look, "data-[state=open]:bg-hover")}>
              {words}
            </P.SubTrigger>
            <P.Portal>
              <P.SubContent collisionPadding={8} className={cn(MENU, "max-h-list")}>
                <Items parts={P} groups={more} onChoose={onChoose} />
              </P.SubContent>
            </P.Portal>
          </P.Sub>
        );
      })}
    </div>
  ));
}

/** Asks for the actions only once the menu is open. */
export function MenuItems({ groups, ...props }: Omit<ItemsProps, "groups"> & { groups: () => MenuGroups }) {
  return <Items groups={groups()} {...props} />;
}
