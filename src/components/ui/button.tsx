import type { ButtonHTMLAttributes, Ref } from "react";
import { cn } from "@/lib/cn";

const VARIANTS = {
  primary: "bg-accent-solid text-white shadow-button hover:bg-accent-solid-hover active:opacity-85",
  secondary: "bg-button text-ink hover:bg-button-hover active:opacity-85 aria-expanded:bg-button-hover",
  ghost: "text-muted hover:bg-hover hover:text-ink active:bg-press aria-expanded:bg-hover aria-expanded:text-ink aria-pressed:bg-press aria-pressed:text-ink",
  danger: "bg-danger-solid text-white hover:bg-danger-solid-hover active:opacity-85",
  link: "h-auto px-0 text-accent-text underline-offset-2 hover:underline active:opacity-70",
};

const SIZES = {
  md: "h-7.5 px-3",
  sm: "h-7 px-2.5",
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
        "inline-flex shrink-0 items-center justify-center gap-1.5 rounded-control text-label font-medium whitespace-nowrap transition disabled:pointer-events-none disabled:opacity-45 [&_svg]:size-4 [&_svg]:shrink-0",
        SIZES[size],
        VARIANTS[variant],
        className,
      )}
      {...props}
    />
  );
}
