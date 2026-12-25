import { Pin } from "lucide-react";
import type { ReactNode } from "react";
import { WindowButtons } from "@/app/window-buttons";
import { IconButton } from "@/components/ui/icon-button";
import { windows } from "@/services/windows";
import { useSettings } from "@/stores/settings";
import { attempt } from "@/stores/toasts";

interface NotetakerHeaderProps {
  title: string;
  /** Where the main window opens. */
  path: string | null;
  /** The state of the recording, below the title. */
  children?: ReactNode;
}

/** Drags the window. Closing it never ends a recording. */
export function NotetakerHeader({ title, path, children }: NotetakerHeaderProps) {
  const expand = () =>
    void attempt(async () => {
      await windows.openMain(path);
      await windows.close();
    });
  return (
    <header data-tauri-drag-region className="shrink-0 px-3">
      <div data-tauri-drag-region className="flex h-topbar items-center gap-2">
        <h1 className="pointer-events-none min-w-0 flex-1 truncate text-label font-semibold">{title}</h1>
        <KeepOnTop />
        <WindowButtons expandLabel="Open in Meeting Desk" onExpand={expand} />
      </div>
      {children && (
        <div data-tauri-drag-region className="flex items-center gap-2 pb-2">
          {children}
        </div>
      )}
    </header>
  );
}

/** Off, the window is covered by whatever is clicked, like any other. The choice is remembered. */
function KeepOnTop() {
  const on = useSettings((s) => s.settings?.floating.notetakerOnTop ?? false);
  return (
    <IconButton
      label={on ? "Stop keeping on top" : "Keep on top"}
      hint={on ? "Stop keeping this window above other apps" : "Keep this window above other apps"}
      aria-pressed={on}
      onClick={() => void attempt(() => windows.keepNotetakerOnTop(!on))}
      className="size-titlebar [&_svg]:size-4"
    >
      <Pin className={on ? "fill-current" : undefined} />
    </IconButton>
  );
}
