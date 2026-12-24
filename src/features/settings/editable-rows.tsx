import { Pencil, Trash2 } from "lucide-react";
import { type ReactNode, useState } from "react";
import { Button } from "@/components/ui/button";
import { IconButton } from "@/components/ui/icon-button";
import { Row } from "@/components/ui/rows";

/** More are shown when a person asks. */
const SHOWN = 8;

export interface EditableRow {
  key: string;
  /** What the buttons call it. */
  name: string;
  title: ReactNode;
  description?: ReactNode;
}

interface EditableRowsProps {
  rows: EditableRow[];
  onEdit: (index: number) => void;
  onRemove: (index: number) => void;
}

/** Things a person has added, each with Edit and Remove. */
export function EditableRows({ rows, onEdit, onRemove }: EditableRowsProps) {
  const [all, setAll] = useState(false);
  return (
    <>
      {rows.slice(0, all ? undefined : SHOWN).map(({ key, name, title, description }, i) => (
        <Row key={key} title={title} description={description}>
          <IconButton label={`Edit ${name}`} hint="Edit" onClick={() => onEdit(i)}>
            <Pencil />
          </IconButton>
          <IconButton label={`Remove ${name}`} hint="Remove" onClick={() => onRemove(i)}>
            <Trash2 />
          </IconButton>
        </Row>
      ))}
      {!all && rows.length > SHOWN && (
        <div className="py-2">
          <Button size="sm" variant="ghost" onClick={() => setAll(true)}>
            Show all {rows.length}
          </Button>
        </div>
      )}
    </>
  );
}
