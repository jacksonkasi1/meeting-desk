import { ChevronDown } from "lucide-react";
import type { ReactNode } from "react";
import { ActionMenu } from "@/components/ui/action-menu";
import { Button } from "@/components/ui/button";
import type { MenuGroups } from "@/components/ui/menu-items";
import { Tooltip } from "@/components/ui/tooltip";

interface SplitButtonProps {
  /** The main part: its icon and words. */
  children: ReactNode;
  onClick: () => void;
  hint?: string;
  shortcut?: string;
  /** The name of the small arrow, such as "More ways to start". */
  menuLabel: string;
  /** What the arrow offers, asked for when it opens. */
  groups: () => MenuGroups;
}

/** The one primary action of a page, and a small arrow with what is close to it. One shape, one thin line between. */
export function SplitButton({ children, onClick, hint, shortcut, menuLabel, groups }: SplitButtonProps) {
  const main = (
    <Button variant="primary" size="sm" onClick={onClick} className="rounded-r-none shadow-none">
      {children}
    </Button>
  );
  return (
    <div className="flex shrink-0 divide-x divide-white/25 rounded-control shadow-button">
      {hint ? <Tooltip content={hint} shortcut={shortcut}>{main}</Tooltip> : main}
      <ActionMenu
        groups={groups}
        trigger={
          <Button variant="primary" size="sm" aria-label={menuLabel} className="rounded-l-none px-1.5 shadow-none aria-expanded:bg-accent-solid-hover">
            <ChevronDown aria-hidden />
          </Button>
        }
      />
    </div>
  );
}
