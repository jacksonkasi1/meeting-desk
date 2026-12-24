/** The keys of a shortcut, each as a key. */
export function Keycaps({ keys }: { keys: string[] }) {
  return (
    <span aria-hidden className="flex items-center justify-center gap-1">
      {keys.map((key) => (
        <kbd
          key={key}
          className="flex h-5.5 min-w-5.5 items-center justify-center rounded-sm border border-line bg-surface px-1.5 font-sans text-caption font-medium text-ink"
        >
          {key}
        </kbd>
      ))}
    </span>
  );
}
