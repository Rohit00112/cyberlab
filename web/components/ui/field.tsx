"use client";
import { createContext, useContext, useId, type ComponentProps, type ReactNode } from "react";
import { ChevronDown } from "lucide-react";
import { cn } from "@/lib/cn";

const Ids = createContext<{ id: string; described?: string; invalid: boolean } | null>(null);

function useControl(props: { id?: string; "aria-describedby"?: string }) {
  const field = useContext(Ids);
  return {
    id: props.id ?? field?.id,
    "aria-describedby": props["aria-describedby"] ?? field?.described,
    "aria-invalid": field?.invalid || undefined,
  };
}

/** Joins a label, a control, a hint and an error, so that all of them are read together. */
export function Field({ label, hint, error, optional, className, children }: {
  label: ReactNode; hint?: ReactNode; error?: string | null; optional?: boolean; className?: string; children: ReactNode;
}) {
  const id = useId();
  const described = [hint && `${id}-hint`, error && `${id}-error`].filter(Boolean).join(" ") || undefined;
  return (
    <Ids value={{ id, described, invalid: Boolean(error) }}>
      <div className={cn("grid content-start gap-1.5", className)}>
        <label htmlFor={id} className="text-sm font-bold">
          {label}
          {optional ? <span className="font-normal text-muted"> (optional)</span> : null}
        </label>
        {children}
        {hint ? <p id={`${id}-hint`} className="text-sm text-muted">{hint}</p> : null}
        {error ? <p id={`${id}-error`} className="text-sm font-bold text-bad">{error}</p> : null}
      </div>
    </Ids>
  );
}

const control =
  "w-full rounded-md border border-line-strong bg-surface px-3 text-base text-ink transition-colors hover:border-ink disabled:cursor-not-allowed disabled:bg-sunken disabled:text-muted aria-invalid:border-2 aria-invalid:border-bad";

export function Input({ className, ...props }: ComponentProps<"input">) {
  return <input {...props} {...useControl(props)} className={cn(control, "h-10", className)} />;
}

export function Textarea({ className, rows = 4, ...props }: ComponentProps<"textarea">) {
  return <textarea rows={rows} {...props} {...useControl(props)} className={cn(control, "py-2", className)} />;
}

/** The select of the browser: it works with every keyboard, screen reader and phone. */
export function Select({ className, children, ...props }: ComponentProps<"select">) {
  return (
    <span className={cn("relative block", className)}>
      <select {...props} {...useControl(props)} className={cn(control, "h-10 appearance-none truncate pr-9")}>{children}</select>
      <ChevronDown aria-hidden className="pointer-events-none absolute top-3 right-3 size-4" />
    </span>
  );
}

export function Checkbox({ children, hint, className, ...props }: ComponentProps<"input"> & { hint?: ReactNode }) {
  const id = useId();
  return (
    <div className={cn("grid gap-1", className)}>
      <label className="flex w-fit items-start gap-2.5">
        <input {...props} type="checkbox" aria-describedby={hint ? id : undefined} className="mt-0.5 size-5 shrink-0 accent-ink" />
        <span>{children}</span>
      </label>
      {hint ? <p id={id} className="pl-7.5 text-sm text-muted">{hint}</p> : null}
    </div>
  );
}

export function FormError({ children }: { children?: string | null }) {
  return (
    <div role="alert" className="empty:hidden">
      {children ? <p className="rounded-md border border-bad bg-bad-soft px-3 py-2 text-sm">{children}</p> : null}
    </div>
  );
}
