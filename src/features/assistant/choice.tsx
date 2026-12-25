import { Check, type LucideIcon } from "lucide-react";
import type { ReactNode } from "react";

/** A line of the menus under the field to write in. */
export const CHOICE =
  "flex min-h-8 w-full items-center gap-2.5 rounded-control px-2.5 py-1 text-left text-label transition-colors hover:bg-hover focus-visible:-outline-offset-2 disabled:pointer-events-none disabled:opacity-45";

interface ChoiceProps {
  icon?: LucideIcon;
  /** In place of a sign, such as the icon of an app. */
  picture?: ReactNode;
  /** Whether it is the one in use. Left out for what is not a choice but leads elsewhere. */
  on?: boolean;
  disabled?: boolean;
  onClick: () => void;
  children: ReactNode;
}

export function Choice({ icon: Icon, picture, on, disabled, onClick, children }: ChoiceProps) {
  return (
    <button type="button" data-nav-item aria-pressed={on} disabled={disabled} onClick={onClick} className={CHOICE}>
      {picture ?? (Icon && <Icon aria-hidden strokeWidth={1.75} className="size-4 shrink-0 text-muted" />)}
      <span className="min-w-0 flex-1 truncate">{children}</span>
      {on && <Check aria-hidden className="size-4 shrink-0 text-accent-text" />}
    </button>
  );
}
