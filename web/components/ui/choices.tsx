"use client";
import { useId } from "react";
import { cn } from "@/lib/cn";

/** One choice out of a few, all visible. Radio buttons, so arrow keys work. */
export function Choices<T extends string>({ label, value, options, onChange, className }: {
  label: string; value: T; options: { value: T; label: string }[]; onChange: (value: T) => void; className?: string;
}) {
  const name = useId();
  return (
    <fieldset className={cn("flex w-fit max-w-full overflow-x-auto rounded-md border border-line-strong bg-surface", className)}>
      <legend className="sr-only">{label}</legend>
      {options.map((option) => (
        <label
          key={option.value}
          className="flex h-10 cursor-pointer items-center border-l border-line-strong px-3 text-sm max-sm:px-2.5 whitespace-nowrap transition-colors first-of-type:border-l-0 hover:bg-sunken has-checked:bg-ink has-checked:font-bold has-checked:text-surface has-focus-visible:outline-3 has-focus-visible:-outline-offset-3 has-focus-visible:outline-[var(--focus)]"
        >
          <input type="radio" name={name} value={option.value} checked={value === option.value} onChange={() => onChange(option.value)} className="sr-only" />
          {option.label}
        </label>
      ))}
    </fieldset>
  );
}
