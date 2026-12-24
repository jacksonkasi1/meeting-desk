import type { LucideIcon } from "lucide-react";
import type { ReactNode } from "react";
import { IconButton } from "@/components/ui/icon-button";

interface PanelHeaderProps {
  title: ReactNode;
  /** The page itself is named by its panel. */
  as?: "h1" | "h2";
  /** `PanelTool`s, the one that closes last. */
  children: ReactNode;
}

/** The first line of a `SidePanel`. */
export function PanelHeader({ title, as: Title = "h2", children }: PanelHeaderProps) {
  return (
    <header className="flex h-12 shrink-0 items-center gap-0.5 pr-2 pl-4">
      <Title className="min-w-0 flex-1 truncate text-label font-medium">{title}</Title>
      {children}
    </header>
  );
}

interface PanelToolProps {
  icon: LucideIcon;
  label: string;
  keys?: string;
  pressed?: boolean;
  onClick: () => void;
}

export function PanelTool({ icon: Icon, label, keys, pressed, onClick }: PanelToolProps) {
  return (
    <IconButton
      label={label}
      shortcut={keys}
      aria-pressed={pressed}
      onClick={onClick}
      className="size-titlebar [&_svg]:size-4"
    >
      <Icon />
    </IconButton>
  );
}
