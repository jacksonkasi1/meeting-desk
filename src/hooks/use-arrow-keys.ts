import type { KeyboardEvent } from "react";

const STEPS: Record<string, number> = { ArrowDown: 1, ArrowUp: -1 };

/** Up, Down, Home and End move focus between `[data-nav-item]` descendants. */
export function onArrowKeys(event: KeyboardEvent<HTMLElement>): void {
  const target = event.target as HTMLElement;
  if (!target.matches("[data-nav-item]")) return;
  const items = [...event.currentTarget.querySelectorAll<HTMLElement>("[data-nav-item]")];
  const step = STEPS[event.key];
  let next: HTMLElement | undefined;
  if (step) next = items[items.indexOf(target) + step];
  else if (event.key === "Home") next = items[0];
  else if (event.key === "End") next = items.at(-1);
  else return;
  event.preventDefault();
  next?.focus();
}
