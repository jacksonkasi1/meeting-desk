import type { LucideIcon } from "lucide-react";
import type { ReactNode } from "react";

interface EmptyStateProps {
  icon: LucideIcon;
  title: string;
  children?: ReactNode;
  actions?: ReactNode;
}

export function EmptyState({ icon: Icon, title, children, actions }: EmptyStateProps) {
  return (
    <div className="flex flex-col items-center px-6 pt-16 @xl:pt-24 text-center">
      <div className="flex size-14 items-center justify-center rounded-full bg-accent-soft">
        <Icon aria-hidden strokeWidth={1.75} className="size-6 text-accent-text" />
      </div>
      <h2 className="mt-5 text-heading font-semibold">{title}</h2>
      {children && <div className="mt-1.5 max-w-sm text-muted">{children}</div>}
      {actions && <div className="mt-5 flex flex-wrap items-center justify-center gap-2">{actions}</div>}
    </div>
  );
}
