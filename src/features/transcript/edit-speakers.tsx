import { Ellipsis } from "lucide-react";
import { type KeyboardEvent, useState } from "react";
import { Button } from "@/components/ui/button";
import { Confirm } from "@/components/ui/confirm";
import { Sheet } from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Menu, MenuItem, MenuLabel } from "@/components/ui/menu";
import { plural } from "@/lib/format";
import { api } from "@/services/api";
import { attempt } from "@/stores/toasts";
import type { Speaker, Transcript } from "@/types";
import { SpeakerDot } from "./speakers";

interface EditSpeakersProps {
  speakers: Speaker[];
  open: boolean;
  onOpenChange: (open: boolean) => void;
  onEdited: (transcript: Transcript) => void;
}

export function EditSpeakers({ speakers, open, onOpenChange, onEdited }: EditSpeakersProps) {
  const [merge, setMerge] = useState<{ from: Speaker; into: Speaker } | null>(null);
  const rename = async (speaker: Speaker, name: string) => {
    const updated = await attempt(() => api.renameSpeaker(speaker.id, name));
    if (updated) onEdited(updated);
  };
  return (
    <Sheet
      open={open}
      onOpenChange={onOpenChange}
      title="Edit speakers"
      description="A new name appears everywhere this person speaks."
    >
      <ul className="space-y-2">
        {speakers.map((speaker) => (
          <SpeakerItem
            // A rename elsewhere, such as undo, starts the field afresh.
            key={`${speaker.id}:${speaker.name}`}
            speaker={speaker}
            others={speakers.filter((s) => s.id !== speaker.id)}
            onRename={(name) => void rename(speaker, name)}
            onMerge={(into) => setMerge({ from: speaker, into })}
          />
        ))}
      </ul>
      {merge && (
        <Confirm
          title={`Merge ${merge.from.name} into ${merge.into.name}?`}
          confirmLabel="Merge Speakers"
          tone="primary"
          onConfirm={async () => onEdited(await api.mergeSpeakers(merge.from.id, merge.into.id))}
          onClose={() => setMerge(null)}
        >
          <p>
            {plural(merge.from.segmentCount, "passage")} will move to {merge.into.name}. You can undo
            this.
          </p>
        </Confirm>
      )}
    </Sheet>
  );
}

interface SpeakerItemProps {
  speaker: Speaker;
  others: Speaker[];
  onRename: (name: string) => void;
  onMerge: (into: Speaker) => void;
}

function SpeakerItem({ speaker, others, onRename, onMerge }: SpeakerItemProps) {
  const [name, setName] = useState(speaker.name);

  const save = () => {
    const next = name.trim();
    if (!next) setName(speaker.name);
    else if (next !== speaker.name) onRename(next);
  };
  const onKeyDown = (event: KeyboardEvent<HTMLInputElement>) => {
    if (event.nativeEvent.isComposing) return;
    if (event.key === "Enter") save();
    if (event.key === "Escape" && name !== speaker.name) {
      // Escape restores the name first; pressed again it closes the panel.
      event.stopPropagation();
      event.nativeEvent.stopImmediatePropagation();
      setName(speaker.name);
    }
  };

  return (
    <li className="flex items-center gap-2">
      <SpeakerDot speaker={speaker} className="mr-1 size-3" />
      <Input
        aria-label={`Name of ${speaker.name}`}
        value={name}
        onChange={(event) => setName(event.target.value)}
        onKeyDown={onKeyDown}
        onBlur={save}
      />
      {others.length > 0 && (
        <Menu
          trigger={
            <Button
              variant="ghost"
              aria-label={`Merge ${speaker.name}`}
              title="Merge with another speaker"
              className="size-9 px-0"
            >
              <Ellipsis />
            </Button>
          }
        >
          <MenuLabel>Same person as</MenuLabel>
          {others.map((other) => (
            <MenuItem key={other.id} onSelect={() => onMerge(other)}>
              <SpeakerDot speaker={other} />
              <span className="truncate">{other.name}</span>
            </MenuItem>
          ))}
        </Menu>
      )}
    </li>
  );
}
