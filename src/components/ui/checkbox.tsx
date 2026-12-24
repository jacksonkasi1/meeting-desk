import { Check } from "lucide-react";
import { Checkbox as Radix } from "radix-ui";

interface CheckboxProps {
  id?: string;
  label?: string;
  checked: boolean;
  onChange: (checked: boolean) => void;
}

export function Checkbox({ id, label, checked, onChange }: CheckboxProps) {
  return (
    <Radix.Root
      id={id}
      aria-label={label}
      checked={checked}
      onCheckedChange={(next) => onChange(next === true)}
      className="flex size-4.5 shrink-0 items-center justify-center rounded-sm border border-line-strong bg-field transition-colors hover:border-ink disabled:opacity-45 data-[state=checked]:border-accent-solid data-[state=checked]:bg-accent-solid"
    >
      <Radix.Indicator>
        <Check aria-hidden strokeWidth={3} className="size-3 text-white" />
      </Radix.Indicator>
    </Radix.Root>
  );
}
