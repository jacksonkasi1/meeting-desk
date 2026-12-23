import type { ButtonHTMLAttributes, Ref } from "react";
import { cn } from "@/lib/cn";

const VARIANTS = {
  primary: "bg-accent-solid text-white hover:bg-accent-solid-hover",
  secondary: "bg-button text-ink hover:bg-button-hover active:bg-button-hover",
  ghost: "text-muted hover:bg-hover hover:text-ink active:bg-press aria-expanded:bg-hover",
  danger: "bg-danger-solid text-white hover:bg-danger-solid-hover",
  link: "h-auto px-0 text-accent-text underline-offset-2 hover:underline",
};

const SIZES = {
  md: "h-9 px-3.5",
  sm: "h-8 px-3 text-label",
};

export interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: keyof typeof VARIANTS;
  size?: keyof typeof SIZES;
  ref?: Ref<HTMLButtonElement>;
}

export function Button({ variant = "secondary", size = "md", className, ...props }: ButtonProps) {
  return (
    <button
      type="button"
      className={cn(
        "inline-flex shrink-0 items-center justify-center gap-2 rounded-control font-medium whitespace-nowrap transition-colors disabled:pointer-events-none disabled:opacity-45 [&_svg]:size-4 [&_svg]:shrink-0",
        SIZES[size],
        VARIANTS[variant],
        className,
      )}
      {...props}
    />
  );
}
