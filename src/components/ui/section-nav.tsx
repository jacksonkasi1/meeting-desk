import { cn } from "@/lib/cn";
import { TAB, TAB_LIST } from "./tab-styles";

interface SectionNavProps<T extends string> {
  label: string;
  sections: { id: T; label: string }[];
  current: T;
  onGo: (section: T) => void;
}

/** Looks like tabs, but goes to a part of one long screen. */
export function SectionNav<T extends string>({ label, sections, current, onGo }: SectionNavProps<T>) {
  return (
    <nav aria-label={label} className={TAB_LIST}>
      {sections.map(({ id, label: name }) => (
        <button
          key={id}
          type="button"
          aria-current={id === current ? "location" : undefined}
          onClick={() => onGo(id)}
          className={cn(TAB, "aria-[current=location]:border-accent aria-[current=location]:text-ink")}
        >
          {name}
        </button>
      ))}
    </nav>
  );
}
