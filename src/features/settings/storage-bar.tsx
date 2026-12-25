import { cn } from "@/lib/cn";
import { bytes } from "@/lib/format";
import type { StorageShare } from "./storage-kinds";

/** How the space is shared. The list below it says the same in words. */
export function StorageBar({ shares }: { shares: StorageShare[] }) {
  const present = shares.filter((share) => share.bytes > 0);
  const words = present.map((share) => `${share.name} ${bytes(share.bytes)}`).join(", ");
  return (
    <div
      role="img"
      aria-label={words ? `Space used: ${words}` : "No space used"}
      className="flex h-3 w-full gap-0.5 overflow-hidden rounded-full"
    >
      {present.map(({ id, name, color, bytes: size }) => (
        <div
          key={id}
          title={`${name}: ${bytes(size)}`}
          // Something small can still be seen.
          className={cn("min-w-2 basis-0", color)}
          style={{ flexGrow: size }}
        />
      ))}
      {present.length === 0 && <div className="flex-1 bg-press" />}
    </div>
  );
}
