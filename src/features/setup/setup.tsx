import type { ComponentType } from "react";
import type { SetupStep } from "@/stores/setup";
import { AssistantStep } from "./assistant-step";
import { DoneStep } from "./done-step";
import { PermissionsStep } from "./permissions-step";
import { StepList } from "./step-list";
import { TryStep } from "./try-step";
import { useAutoUse } from "./use-auto-use";
import { WelcomeStep } from "./welcome-step";
import { WordsStep } from "./words-step";

const STEPS: Record<SetupStep, ComponentType> = {
  welcome: WelcomeStep,
  permissions: PermissionsStep,
  words: WordsStep,
  assistant: AssistantStep,
  try: TryStep,
  done: DoneStep,
};

/** The guided first setup. It takes the whole window until it is over or skipped. */
export function Setup({ step }: { step: SetupStep }) {
  const Step = STEPS[step];
  useAutoUse();
  return (
    <div className="@container flex h-full flex-col overflow-clip bg-sidebar">
      <header data-tauri-drag-region className="flex h-topbar shrink-0 items-center border-b border-line pr-3 pl-lights">
        <StepList step={step} />
      </header>
      <Step key={step} />
    </div>
  );
}
