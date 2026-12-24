import Link from "next/link";
import type { ReactNode } from "react";
import { ChevronLeft } from "lucide-react";
import { cn } from "@/lib/cn";

export function PageHeader({ title, children, actions, back, sign }: {
  title: ReactNode; children?: ReactNode; actions?: ReactNode; back?: { href: string; label: string }; sign?: ReactNode;
}) {
  return (
    <header className="mb-6 sm:mb-8">
      {back ? (
        <Link href={back.href} className="mb-3 -ml-1 inline-flex items-center gap-1 text-sm hover:underline">
          <ChevronLeft aria-hidden className="size-4" />
          {back.label}
        </Link>
      ) : null}
      <div className="flex flex-wrap items-start justify-between gap-x-6 gap-y-4">
        <div className="flex min-w-0 items-start gap-4">
          {sign}
          <div className="min-w-0">
            <h1 className="break-words">{title}</h1>
            {children ? <div className="mt-2 max-w-prose text-muted">{children}</div> : null}
          </div>
        </div>
        {actions ? <div className="flex flex-wrap gap-2">{actions}</div> : null}
      </div>
    </header>
  );
}

export function Section({ title, note, actions, className, children }: {
  title: ReactNode; note?: ReactNode; actions?: ReactNode; className?: string; children: ReactNode;
}) {
  return (
    <section className={cn("mt-10 first:mt-0", className)}>
      <div className="mb-3 flex flex-wrap items-end justify-between gap-x-4 gap-y-2">
        <div>
          <h2>{title}</h2>
          {note ? <p className="mt-0.5 max-w-prose text-sm text-muted">{note}</p> : null}
        </div>
        {actions}
      </div>
      {children}
    </section>
  );
}

/** Related numbers in one strip. */
export function Figures({ items }: { items: { label: string; value: ReactNode; note?: ReactNode }[] }) {
  return (
    <dl className="panel grid grid-cols-2 gap-px overflow-hidden bg-line sm:grid-cols-[repeat(auto-fit,minmax(9rem,1fr))]">
      {items.map(({ label, value, note }) => (
        <div key={label} className="flex flex-col bg-surface px-4 py-3 max-sm:last:odd:col-span-2">
          <dt className="text-sm text-muted">{label}</dt>
          <dd className="nums mt-0.5 text-2xl font-extrabold">{value}</dd>
          {note ? <dd className="text-sm text-muted">{note}</dd> : null}
        </div>
      ))}
    </dl>
  );
}

export function Details({ items }: { items: [string, ReactNode][] }) {
  return (
    <dl className="grid grid-cols-[auto_1fr] gap-x-5 gap-y-2 text-sm">
      {items.map(([label, value]) => (
        <div key={label} className="contents">
          <dt className="text-muted">{label}</dt>
          <dd className="min-w-0 break-words">{value}</dd>
        </div>
      ))}
    </dl>
  );
}

export function Meter({ value, max = 100, label, color = "var(--ink)", className }: {
  value: number; max?: number; label: string; color?: string; className?: string;
}) {
  const share = max > 0 ? Math.min(1, Math.max(0, value / max)) : 0;
  return (
    <div
      role="meter" aria-label={label} aria-valuemin={0} aria-valuemax={max} aria-valuenow={value}
      className={cn("h-2 overflow-hidden rounded-sm bg-sunken", className)}
    >
      <div style={{ width: `${share * 100}%`, background: color }} className="h-full transition-[width] duration-300" />
    </div>
  );
}
