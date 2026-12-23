import type { Settings } from "@/types";

/** What every settings panel receives. */
export interface PanelProps {
  settings: Settings;
  update: (patch: Partial<Settings>) => void;
}
