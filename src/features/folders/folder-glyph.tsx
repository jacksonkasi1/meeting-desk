import { Folder as Plain } from "lucide-react";
import { cn } from "@/lib/cn";
import type { Folder } from "@/types";
import { FOLDER_COLORS, FOLDER_ICONS } from "./folder-look";

/** The picture of a folder in its colour. */
export function FolderGlyph({ folder: { icon, color }, className }: { folder: Pick<Folder, "icon" | "color">; className?: string }) {
  const Icon = FOLDER_ICONS.find(({ id }) => id === icon)?.icon ?? Plain;
  const text = FOLDER_COLORS.find(({ id }) => id === color)?.text;
  return <Icon aria-hidden strokeWidth={1.75} className={cn("size-4 shrink-0", text, className)} />;
}
