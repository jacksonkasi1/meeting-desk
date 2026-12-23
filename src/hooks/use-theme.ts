import { useEffect, useSyncExternalStore } from "react";
import type { Appearance } from "@/types";

const QUERY = "(prefers-color-scheme: dark)";

function onSystemChange(changed: () => void): () => void {
  const system = window.matchMedia(QUERY);
  system.addEventListener("change", changed);
  return () => system.removeEventListener("change", changed);
}

/** Whether the app is dark now; "system" follows macOS while the app is open. */
export function useIsDark(appearance: Appearance): boolean {
  const system = useSyncExternalStore(onSystemChange, () => window.matchMedia(QUERY).matches);
  return appearance === "system" ? system : appearance === "dark";
}

/** Applies the theme class. */
export function useTheme(appearance: Appearance): void {
  const dark = useIsDark(appearance);
  useEffect(() => {
    document.documentElement.classList.toggle("dark", dark);
  }, [dark]);
}
