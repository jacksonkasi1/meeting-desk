import { Trash2 } from "lucide-react";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { IconButton } from "@/components/ui/icon-button";
import { Menu, MenuItem, MenuLabel } from "@/components/ui/menu";
import { Row } from "@/components/ui/rows";
import { Select } from "@/components/ui/select";
import { api } from "@/services/api";
import { attempt } from "@/stores/toasts";
import type { AppStyle, RunningApp, WritingStyle } from "@/types";
import { STYLES } from "./writing-styles";

interface AppStylesProps {
  styles: AppStyle[];
  /** What a new one begins with. */
  usual: WritingStyle;
  onChange: (styles: AppStyle[]) => void;
}

/** Apps in which dictated text gets another style. */
export function AppStyles({ styles, usual, onChange }: AppStylesProps) {
  const [running, setRunning] = useState<RunningApp[] | null>(null);
  const load = async () => setRunning((await attempt(api.runningApps)) ?? []);
  const others = running?.filter(({ app }) => !styles.some((style) => style.app === app));
  return (
    <>
      <Row title="Apps with their own style" description="Everywhere else, the style above is used.">
        <Menu
          trigger={
            <Button size="sm" onPointerDown={() => void load()} onKeyDown={() => void load()}>
              Add App
            </Button>
          }
        >
          {!others && <MenuLabel>Looking…</MenuLabel>}
          {others?.length === 0 && <MenuLabel>Open the app first, then add it here.</MenuLabel>}
          {others?.map(({ app, name, icon }) => (
            <MenuItem key={app} onSelect={() => onChange([...styles, { app, name, style: usual }])}>
              {icon && <img src={icon} alt="" className="size-4" />}
              {name}
            </MenuItem>
          ))}
        </Menu>
      </Row>
      {styles.map((entry) => (
        <Row key={entry.app} title={entry.name}>
          <Select
            label={`Style in ${entry.name}`}
            value={entry.style}
            options={STYLES}
            onChange={(style) => onChange(styles.map((old) => (old === entry ? { ...entry, style } : old)))}
            className="w-40"
          />
          <IconButton
            label={`Remove ${entry.name}`}
            hint="Remove"
            onClick={() => onChange(styles.filter((old) => old !== entry))}
          >
            <Trash2 />
          </IconButton>
        </Row>
      ))}
    </>
  );
}
