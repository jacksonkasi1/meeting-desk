import { type ReactNode, useEffect, useRef } from "react";
import { Button } from "@/components/ui/button";
import { SetupStatus } from "./setup-status";
import { type SetupStep, stepAfter, stepBefore, useSetup } from "@/stores/setup";

interface SetupPageProps {
  step: SetupStep;
  title: string;
  /** One or two sentences under the title. */
  text?: ReactNode;
  /** Nothing is left to do here, so going on is the main thing. */
  done?: boolean;
  /** In place of Skip and Continue. */
  actions?: ReactNode;
  children?: ReactNode;
}

/** One step: what it is about, its controls, and the way back and on. */
export function SetupPage({ step, title, text, done = false, actions, children }: SetupPageProps) {
  const show = useSetup((s) => s.show);
  const heading = useRef<HTMLHeadingElement>(null);
  const before = stepBefore(step);
  const after = stepAfter(step);
  // A new step takes the keyboard, so that it is read and Tab goes on from its top.
  useEffect(() => heading.current?.focus({ preventScroll: true }), []);
  return (
    <>
      <main className="gutter min-h-0 flex-1 overflow-y-auto bg-canvas">
        <div className="mx-auto w-full max-w-settings animate-rise-in px-5 pt-8 pb-10 @xl:px-8 @5xl:pt-14">
          <h1 ref={heading} tabIndex={-1} className="text-title font-semibold tracking-tight outline-none">
            {title}
          </h1>
          {text && <p className="mt-1.5 max-w-prose text-muted">{text}</p>}
          <div className="mt-6">{children}</div>
        </div>
      </main>
      <footer className="flex h-footer shrink-0 items-center justify-between gap-3 border-t border-line bg-canvas px-5 @xl:px-8">
        <div className="flex min-w-0 items-center gap-4">
          {before && <Button variant="ghost" onClick={() => show(before)}>Back</Button>}
          {/* The last step shows the download itself. */}
          {step !== "done" && <SetupStatus />}
        </div>
        <div className="flex items-center gap-2">
          {actions ??
            (after && (
              <Button variant={done ? "primary" : "secondary"} onClick={() => show(after)}>
                {done ? "Continue" : "Skip for Now"}
              </Button>
            ))}
        </div>
      </footer>
    </>
  );
}
