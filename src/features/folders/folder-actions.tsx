import { ArrowUpRight, Palette, Pencil, Trash2 } from "lucide-react";
import type { MenuGroups } from "@/components/ui/menu-items";
import type { AskFolder } from "./folder-dialogs";

/** The menu of a folder, from its "…" and from a right-click. */
export function folderActions(ask: AskFolder, open?: () => void): MenuGroups {
  const list = open !== undefined;
  return [
    [open && { id: "open", label: "Open", icon: <ArrowUpRight />, shortcut: "Return", run: open }],
    [
      {
        id: "rename",
        label: "Rename",
        icon: <Pencil />,
        shortcut: list ? "F2" : undefined,
        run: () => ask("rename"),
      },
      { id: "look", label: "Icon and Color…", icon: <Palette />, run: () => ask("look") },
    ],
    [
      {
        id: "delete",
        label: "Delete…",
        icon: <Trash2 />,
        shortcut: list ? "Delete" : undefined,
        danger: true,
        run: () => ask("delete"),
      },
    ],
  ];
}
