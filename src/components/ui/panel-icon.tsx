import { cn } from "@/lib/cn";

interface PanelIconProps {
  /** The side of the window the panel stands on. */
  side: "left" | "right";
  /** The panel is showing, so its part of the picture is filled. */
  open: boolean;
  className?: string;
}

/**
 * A window with a panel at one side. Both panel buttons use it, so they read
 * as a pair. The filled part grows and shrinks in a frame that stays still.
 */
export function PanelIcon({ side, open, className }: PanelIconProps) {
  return (
    <svg
      aria-hidden
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth={1.75}
      className={cn("size-4", side === "right" && "-scale-x-100", className)}
    >
      <rect x="3" y="4" width="18" height="16" rx="4" />
      <rect
        x="6.5"
        y="7.5"
        width="6"
        height="9"
        rx="1"
        fill="currentColor"
        stroke="none"
        className={cn("origin-left transition-transform duration-panel transform-fill", !open && "scale-x-35")}
      />
    </svg>
  );
}
