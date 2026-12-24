import { AArrowUp } from "lucide-react";
import { IconButton } from "@/components/ui/icon-button";
import { Menu, MenuChoice } from "@/components/ui/menu";
import { changeDesk, useQuickNotes } from "@/stores/quick-notes";

const SIZES = [
  { value: "0", label: "Small" },
  { value: "1", label: "Normal" },
  { value: "2", label: "Large" },
];

/** How large the words of all notes are. */
export function TextSize() {
  const size = useQuickNotes((s) => s.desk?.textSize ?? 1);
  return (
    <Menu
      align="start"
      trigger={
        <IconButton label="Text size" side="right">
          <AArrowUp />
        </IconButton>
      }
    >
      <MenuChoice
        label="Text size"
        value={String(size)}
        options={SIZES}
        onChange={(next) => void changeDesk({ textSize: Number(next) })}
      />
    </Menu>
  );
}
