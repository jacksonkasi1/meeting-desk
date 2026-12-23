import type { ReactNode } from "react";
import { Button, type ButtonProps } from "@/components/ui/button";
import { Tooltip } from "@/components/ui/tooltip";
import { cn } from "@/lib/cn";

interface IconButtonProps extends Omit<ButtonProps, "size"> {
  /** Accessible name, and the tooltip unless `hint` is given. */
  label: string;
  hint?: ReactNode;
}

export function IconButton({ label, hint, className, variant = "ghost", ...props }: IconButtonProps) {
  return (
    <Tooltip content={hint ?? label}>
      <Button
        variant={variant}
        aria-label={label}
        className={cn("size-8 px-0 [&_svg]:size-4.5", className)}
        {...props}
      />
    </Tooltip>
  );
}
