/** Two voices on a desk: a level meter above a baseline. */
export function AppIcon({ className }: { className?: string }) {
  return (
    <svg viewBox="0 0 28 28" aria-hidden className={className}>
      <rect width="28" height="28" rx="7" className="fill-accent-solid" />
      <g stroke="white" strokeWidth="2.2" strokeLinecap="round">
        <path d="M7.5 13v3M11.8 8.5V16M16.2 11v5M20.5 7v9" />
        <path d="M7.5 20.5h13" opacity="0.7" />
      </g>
    </svg>
  );
}
