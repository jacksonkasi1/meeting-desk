import { cn } from "@/lib/cn";
import { SETUP_STEPS, type SetupStep, useSetup } from "@/stores/setup";
import { STEP_NAME } from "./steps";

/** Where a person is, and a way to any other step. */
export function StepList({ step }: { step: SetupStep }) {
  const show = useSetup((s) => s.show);
  return (
    <nav aria-label="Setup steps" className="min-w-0">
      <ol className="flex items-center gap-1">
        {SETUP_STEPS.map((name, index) => {
          const current = name === step;
          return (
            <li key={name}>
              <button
                type="button"
                aria-current={current ? "step" : undefined}
                onClick={() => show(name)}
                className="group flex h-7 items-center gap-1.5 rounded-control px-1.5 text-label font-medium text-muted transition-colors hover:bg-hover hover:text-ink aria-[current=step]:text-ink"
              >
                <span
                  aria-hidden
                  className={cn(
                    "flex size-5 items-center justify-center rounded-full text-caption tabular-nums transition-colors",
                    current ? "bg-accent-solid text-white" : "bg-press text-ink",
                  )}
                >
                  {index + 1}
                </span>
                <span className={cn(!current && "sr-only @4xl:not-sr-only")}>{STEP_NAME[name]}</span>
              </button>
            </li>
          );
        })}
      </ol>
    </nav>
  );
}
