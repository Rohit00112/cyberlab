import type { ComponentProps, ReactNode } from "react";
import { cn } from "@/lib/cn";

/** A wide table scrolls inside its frame, also with the keyboard. */
export function Table({ label, className, children }: { label: string; className?: string; children: ReactNode }) {
  return (
    <div role="region" aria-label={label} tabIndex={0} className="panel relative overflow-x-auto">
      <table className={cn("w-full border-collapse text-sm [&_tbody_tr]:border-t [&_tbody_tr:hover]:bg-ground", className)}>{children}</table>
    </div>
  );
}

export function Head({ columns }: { columns: (string | { label: string; right?: boolean; hidden?: boolean })[] }) {
  return (
    <thead>
      <tr>
        {columns.map((column) => {
          const { label, right, hidden } = typeof column === "string" ? { label: column, right: false, hidden: false } : column;
          return (
            <th key={label} scope="col" className={cn("px-4 py-2.5 text-left font-normal whitespace-nowrap text-muted", right && "text-right")}>
              {hidden ? <span className="sr-only">{label}</span> : label}
            </th>
          );
        })}
      </tr>
    </thead>
  );
}

export function Cell({ right, className, ...props }: ComponentProps<"td"> & { right?: boolean }) {
  return <td className={cn("px-4 py-2.5 align-middle", right && "nums text-right", className)} {...props} />;
}
