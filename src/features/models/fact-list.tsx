/** Terms and their values. Those without a value are left out. */
export function FactList({ facts }: { facts: Record<string, string | false> }) {
  return (
    <dl className="space-y-2 text-label">
      {Object.entries(facts).map(
        ([term, value]) =>
          value && (
            <div key={term} className="flex gap-4">
              <dt className="w-32 shrink-0 text-muted">{term}</dt>
              <dd data-selectable className="min-w-0 break-words">
                {value}
              </dd>
            </div>
          ),
      )}
    </dl>
  );
}
