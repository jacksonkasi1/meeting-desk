import type { ReactNode } from "react";

interface FieldProps {
  label: string;
  htmlFor?: string;
  hint?: ReactNode;
  children: ReactNode;
}

export function Field({ label, htmlFor, hint, children }: FieldProps) {
  return (
    <div>
      <label htmlFor={htmlFor} className="mb-1.5 block text-label font-medium">
        {label}
      </label>
      {children}
      {hint && <p className="mt-1.5 text-caption text-muted">{hint}</p>}
    </div>
  );
}
