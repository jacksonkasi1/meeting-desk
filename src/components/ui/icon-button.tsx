import type { ComponentProps, ReactNode } from "react";
import { Button, type ButtonProps } from "@/components/ui/button";
import { Tooltip } from "@/components/ui/tooltip";
import { cn } from "@/lib/cn";

interface IconButtonProps extends Omit<ButtonProps, "size"> {
  /** Accessible name, and the tooltip unless `hint` is given. */
  label: string;
  hint?: ReactNode;
  /** Shown quietly in the tooltip, such as "⌘F". */
  shortcut?: string;
  /** Where the tooltip appears. */
  side?: ComponentProps<typeof Tooltip>["side"];
}

/** A small action as a familiar icon, named by its tooltip. */
export function IconButton({ label, hint, shortcut, side, className, variant = "ghost", ...props }: IconButtonProps) {
  return (
    <Tooltip content={hint ?? label} shortcut={shortcut} side={side}>
      <Button
        variant={variant}
        aria-label={label}
        className={cn("size-8 px-0 [&_svg]:size-4.5 [&_svg]:stroke-[1.75]", className)}
        {...props}
      />
    </Tooltip>
  );
}
