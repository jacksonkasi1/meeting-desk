import { Moon, PanelLeft, Sun } from "lucide-react";
import { IconButton } from "@/components/ui/icon-button";
import { useIsDark } from "@/hooks/use-theme";
import { useLayout } from "@/stores/layout";
import { useSettings } from "@/stores/settings";
import type { Appearance } from "@/types";

/** The strip that drags the window, aligned vertically with the macOS traffic lights. */
export function TopBar({ appearance }: { appearance: Appearance }) {
  return (
    <div
      data-tauri-drag-region
      className="flex h-topbar shrink-0 items-center justify-between pr-3.5 pl-lights"
    >
      <SidebarButton />
      <ThemeButton appearance={appearance} />
    </div>
  );
}

function SidebarButton() {
  const { collapsed, toggleSidebar } = useLayout();
  const label = collapsed ? "Show sidebar" : "Hide sidebar";
  return (
    <IconButton
      label={label}
      hint={`${label} (⌘B)`}
      onClick={toggleSidebar}
      className="size-titlebar text-muted hover:text-ink"
    >
      <PanelLeft strokeWidth={1.75} />
    </IconButton>
  );
}

function ThemeButton({ appearance }: { appearance: Appearance }) {
  const update = useSettings((s) => s.update);
  const dark = useIsDark(appearance);
  return (
    <IconButton
      label={dark ? "Switch to light" : "Switch to dark"}
      onClick={() => void update({ appearance: dark ? "light" : "dark" })}
      className="size-titlebar text-muted hover:text-ink"
    >
      {dark ? <Sun strokeWidth={1.75} /> : <Moon strokeWidth={1.75} />}
    </IconButton>
  );
}
