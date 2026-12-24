import { type Editor, useEditorState } from "@tiptap/react";
import { ChevronDown } from "lucide-react";
import { Popover as Radix } from "radix-ui";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { Tooltip } from "@/components/ui/tooltip";
import { TEXT_STYLES } from "./block-styles";
import { StyleList } from "./style-list";

const stay = (event: Event) => event.preventDefault();

/** What the selected lines are, and what else they can be. */
export function StylePicker({ editor }: { editor: Editor }) {
  const [open, setOpen] = useState(false);
  const [active, setActive] = useState(0);
  const index = useEditorState({
    editor,
    selector: () => Math.max(0, TEXT_STYLES.findIndex((style) => style.isActive(editor))),
  });
  const current = TEXT_STYLES[index];
  return (
    <Radix.Root open={open} onOpenChange={setOpen}>
      <Tooltip content="Style">
        <Radix.Trigger asChild>
          <Button
            size="sm"
            variant="ghost"
            aria-label={`Style: ${current?.label}`}
            onClick={() => setActive(index)}
            className="gap-1 px-2"
          >
            {current?.label} <ChevronDown />
          </Button>
        </Radix.Trigger>
      </Tooltip>
      <Radix.Portal>
        <Radix.Content
          align="start"
          sideOffset={8}
          collisionPadding={8}
          aria-label="Style"
          onOpenAutoFocus={stay}
          onCloseAutoFocus={stay}
          className="z-50 rounded-card bg-raised shadow-pop outline-none animate-fade-in"
        >
          <StyleList
            label="Style"
            styles={TEXT_STYLES}
            active={active}
            current={current}
            onActive={setActive}
            onChoose={(style) => {
              setOpen(false);
              style.run(editor);
            }}
          />
        </Radix.Content>
      </Radix.Portal>
    </Radix.Root>
  );
}
