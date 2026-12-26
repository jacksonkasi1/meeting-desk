import { AudioLines, Blocks, BookA, HardDrive, Lock, Mic, PenLine, Settings as Gear } from "lucide-react";
import { type ComponentType, type ReactNode, useLayoutEffect, useRef } from "react";
import { COLUMN } from "@/components/page";
import { TabPanel, TabRail, TabsRoot } from "@/components/ui/tabs";
import { cn } from "@/lib/cn";
import { go, type SettingsTab } from "@/stores/nav";
import { useSettings } from "@/stores/settings";
import type { Settings } from "@/types";
import { AiAppsSettings } from "./ai-apps";
import { DictationSettings } from "./dictation-settings";
import { DictionarySettings } from "./dictionary";
import { GeneralSettings } from "./general-settings";
import { ImproveSettings } from "./improve-settings";
import type { PanelProps } from "./panel";
import { PrivacySettings } from "./privacy-settings";
import { RecordingSettings } from "./recording-settings";
import { StorageSettings } from "./storage-settings";

interface Section {
  id: SettingsTab;
  label: string;
  icon: ReactNode;
  Panel: ComponentType<PanelProps>;
}

const SECTIONS: Section[] = [
  { id: "general", label: "General", icon: <Gear />, Panel: GeneralSettings },
  { id: "recording", label: "Recording", icon: <Mic />, Panel: RecordingSettings },
  { id: "dictation", label: "Dictation", icon: <AudioLines />, Panel: DictationSettings },
  { id: "writing", label: "Writing", icon: <PenLine />, Panel: ImproveSettings },
  { id: "dictionary", label: "Dictionary", icon: <BookA />, Panel: DictionarySettings },
  { id: "privacy", label: "Privacy", icon: <Lock />, Panel: PrivacySettings },
  { id: "storage", label: "Storage", icon: <HardDrive />, Panel: StorageSettings },
  { id: "apps", label: "AI apps", icon: <Blocks />, Panel: AiAppsSettings },
];

/** The sections down the side, and the chosen one beside them. */
export function SettingsScreen({ tab }: { tab: SettingsTab }) {
  const settings = useSettings((s) => s.settings);
  const save = useSettings((s) => s.update);
  const body = useRef<HTMLDivElement>(null);
  // Every section starts at its top.
  useLayoutEffect(() => {
    if (body.current) body.current.scrollTop = 0;
  }, [tab]);
  if (!settings) return null;
  const update = (patch: Partial<Settings>) => void save(patch);
  return (
    <TabsRoot
      orientation="vertical"
      value={tab}
      onValueChange={(next) => go({ name: "settings", tab: next as SettingsTab })}
      className="@container h-full"
    >
      <div className={cn(COLUMN, "flex h-full gap-3 pr-0! @2xl:gap-6 @3xl:gap-10")}>
        <div className="w-9 shrink-0 pt-6 @2xl:w-44">
          <h1 className="sr-only pb-5 pl-2.5 text-title font-semibold tracking-tight @2xl:not-sr-only @2xl:pb-5 @2xl:pl-2.5">Settings</h1>
          <TabRail label="Settings sections" tabs={SECTIONS} />
        </div>
        <div ref={body} className="gutter min-w-0 flex-1 overflow-y-auto pr-5 pl-1 @xl:pr-8">
          {SECTIONS.map(({ id, label, Panel }) => (
            <TabPanel key={id} value={id} className="max-w-settings pt-6 pb-10 outline-none">
              <h2 className="pb-5 text-title font-semibold tracking-tight">{label}</h2>
              <Panel settings={settings} update={update} />
            </TabPanel>
          ))}
        </div>
      </div>
    </TabsRoot>
  );
}
