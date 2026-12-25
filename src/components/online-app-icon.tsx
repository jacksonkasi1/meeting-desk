import { Cloud } from "lucide-react";
import { useEffect } from "react";
import { cn } from "@/lib/cn";
import { loadIcons, useOnline } from "@/stores/online";
import type { OnlineApp } from "@/types";

/** The icon the app has in the Dock, or a cloud when it is not known. */
export function OnlineAppIcon({ app, className }: { app: OnlineApp; className?: string }) {
  const picture = useOnline((s) => s.icons?.[app]);
  useEffect(loadIcons, []);
  if (picture) return <img src={picture} alt="" data-app={app} className={cn("size-4 shrink-0", className)} />;
  return <Cloud aria-hidden strokeWidth={1.75} className={cn("size-4 shrink-0 text-muted", className)} />;
}
