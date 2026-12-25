import { Check } from "lucide-react";
import { DropdownMenu as Radix } from "radix-ui";
import type { ComponentProps, ReactNode } from "react";
import type { Option } from "@/components/ui/select";
import { cn } from "@/lib/cn";
import { MENU, MENU_ITEM, MENU_LINE } from "./menu-styles";

interface MenuProps {
  trigger: ReactNode;
  children: ReactNode;
  align?: "start" | "end";
  /** After the keyboard is back at the trigger: the time for what an item opens (`useMenuChoice`). */
  onClosed?: () => void;
}

export function Menu({ trigger, children, align = "end", onClosed }: MenuProps) {
  return (
    <Radix.Root>
      <Radix.Trigger asChild>{trigger}</Radix.Trigger>
      <Radix.Portal>
        <Radix.Content
          align={align}
          sideOffset={4}
          collisionPadding={8}
          onCloseAutoFocus={onClosed}
          className={cn(MENU, "max-h-(--radix-dropdown-menu-content-available-height)")}
        >
          {children}
        </Radix.Content>
      </Radix.Portal>
    </Radix.Root>
  );
}

interface MenuItemProps extends ComponentProps<typeof Radix.Item> {
  danger?: boolean;
}

export function MenuItem({ danger, className, ...props }: MenuItemProps) {
  return (
    <Radix.Item
      className={cn(
        MENU_ITEM,
        danger ? "text-danger-text" : "[&_svg]:text-muted",
        className,
      )}
      {...props}
    />
  );
}

export function MenuSeparator() {
  return <Radix.Separator className={MENU_LINE} />;
}

export function MenuLabel({ children }: { children: ReactNode }) {
  return <Radix.Label className="px-2.5 py-1.5 text-caption text-muted">{children}</Radix.Label>;
}

interface MenuChoiceProps<T extends string> {
  label: string;
  value: T;
  options: Option<T>[];
  onChange: (value: T) => void;
}

/** One choice out of a few, with a check mark at the current one. */
export function MenuChoice<T extends string>({ label, value, options, onChange }: MenuChoiceProps<T>) {
  return (
    <Radix.RadioGroup aria-label={label} value={value} onValueChange={(next) => onChange(next as T)}>
      <MenuLabel>{label}</MenuLabel>
      {options.map((option) => (
        <Radix.RadioItem
          key={option.value}
          value={option.value}
          className={cn(MENU_ITEM, "gap-6")}
        >
          {option.label}
          <Radix.ItemIndicator className="ml-auto">
            <Check aria-hidden className="size-4 text-accent-text" />
          </Radix.ItemIndicator>
        </Radix.RadioItem>
      ))}
    </Radix.RadioGroup>
  );
}
