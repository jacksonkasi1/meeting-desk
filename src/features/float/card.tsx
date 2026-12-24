import { X } from "lucide-react";
import { type ReactNode, useLayoutEffect, useRef } from "react";
import { BarButton } from "@/features/dictation/bar-button";
import { cn } from "@/lib/cn";
import { dictation } from "@/services/float";
import type { FloatPlace } from "@/types";
import { ORIGIN } from "./places";
import { tell } from "./tell";

interface CardProps {
  place: FloatPlace;
  icon: ReactNode;
  title: string;
  pointed: string | null;
  onHeight: (height: number) => void;
  /** Forgets the dictation unless something else is meant. */
  onClose?: () => void;
  children?: ReactNode;
  /** What can be done, at the end. */
  actions?: ReactNode;
}

const CLOSE = "Close";

const dismiss = () => tell(dictation.dismiss());

/** A small card in place of the bar, for what a person has to see. */
export function Card({ place, icon, title, pointed, onHeight, onClose = dismiss, children, actions }: CardProps) {
  const card = useRef<HTMLElement>(null);
  useLayoutEffect(() => onHeight(card.current?.offsetHeight ?? 0));
  return (
    <section
      ref={card}
      aria-label={title}
      className={cn(
        "w-dictation-open max-w-full rounded-panel border border-float-line bg-float p-3 text-label text-float-ink animate-float-in",
        ORIGIN[place],
      )}
    >
      <header className="flex items-start gap-2">
        <span aria-hidden className="mt-0.5 shrink-0 [&_svg]:size-4">{icon}</span>
        <h1 className="min-w-0 flex-1 font-medium break-words">
          <span role="status">{title}</span>
        </h1>
        <BarButton label={CLOSE} pointed={pointed === CLOSE} onPress={onClose} className="-mt-0.5">
          <X strokeWidth={2.5} />
        </BarButton>
      </header>
      {children}
      {actions && <footer className="mt-2.5 flex items-center justify-end gap-1.5">{actions}</footer>}
    </section>
  );
}
