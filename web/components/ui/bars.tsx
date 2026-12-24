import type { ReactNode } from "react";

/**
 * Magnitudes of one measure as horizontal bars from a shared zero line, in one colour. Every bar has its label and
 * its value as text, so nothing depends on colour or on hovering.
 */
export function Bars({ label, items }: { label: string; items: { key: string; name: ReactNode; value: number; shown: string; hint?: string }[] }) {
  const max = Math.max(...items.map((item) => item.value), 0);
  return (
    <ul aria-label={label} className="grid gap-1">
      {items.map(({ key, name, value, shown, hint }) => (
        <li key={key} title={hint} className="grid grid-cols-[minmax(6rem,12rem)_1fr] items-center gap-3 rounded-sm py-1 hover:bg-ground">
          <span className="truncate text-right text-sm">{name}</span>
          <span className="flex items-center gap-2 border-l border-line-strong">
            <span aria-hidden style={{ width: `${max > 0 ? (value / max) * 82 : 0}%` }} className="h-4 rounded-r-md bg-ink" />
            <span className="nums text-sm font-bold">{shown}</span>
          </span>
        </li>
      ))}
    </ul>
  );
}
