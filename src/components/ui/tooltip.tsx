import { Tooltip as Radix } from "radix-ui";
import { type ComponentProps, type FocusEvent, type ReactNode, useState } from "react";

/** After one tooltip the next opens at once, for this long. */
const FOLLOWING_MS = 1000;

export const TooltipProvider = (props: ComponentProps<typeof Radix.Provider>) => (
  <Radix.Provider skipDelayDuration={FOLLOWING_MS} {...props} />
);

/** Closing a menu or dialog gives the keyboard back; only a person using keys needs the name then. */
const onlyForKeys = (event: FocusEvent) => {
  if (!event.currentTarget.matches(":focus-visible")) event.preventDefault();
};

interface TooltipProps {
  content: ReactNode;
  /** As on a Mac's menus: "⌘F", "Return". */
  shortcut?: string;
  side?: ComponentProps<typeof Radix.Content>["side"];
  children: ReactNode;
}

export function Tooltip({ content, shortcut, side, children }: TooltipProps) {
  // There are hundreds of these on a screen and one is open: what it shows is only made then.
  const [open, setOpen] = useState(false);
  return (
    <Radix.Root open={open} onOpenChange={setOpen}>
      <Radix.Trigger asChild onFocus={onlyForKeys}>
        {children}
      </Radix.Trigger>
      {open && (
        <Radix.Portal>
          <Radix.Content
            side={side}
            sideOffset={6}
            collisionPadding={8}
            className="z-50 max-w-64 rounded-control bg-ink px-2 py-1 text-caption text-canvas shadow-pop data-[state=delayed-open]:animate-fade-in"
          >
            {content}
            {shortcut && <kbd className="ml-2 font-sans opacity-65">{shortcut}</kbd>}
          </Radix.Content>
        </Radix.Portal>
      )}
    </Radix.Root>
  );
}
