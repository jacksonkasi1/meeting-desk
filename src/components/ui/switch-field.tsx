import { Switch } from "@/components/ui/switch";

interface SwitchFieldProps {
  label: string;
  hint?: string;
  /** For screen readers, when the label alone does not say what it belongs to. */
  fullLabel?: string;
  checked: boolean;
  disabled?: boolean;
  onChange: (checked: boolean) => void;
}

/** A switch with its label and hint beside it, for use outside a Row. */
export function SwitchField({ label, hint, fullLabel = label, ...control }: SwitchFieldProps) {
  return (
    <div className="flex items-center justify-between gap-4">
      <div className="text-label">
        {label}
        {hint && <p className="text-caption text-muted">{hint}</p>}
      </div>
      <Switch label={fullLabel} {...control} />
    </div>
  );
}
