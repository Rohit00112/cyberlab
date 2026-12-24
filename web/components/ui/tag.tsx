import type { ReactNode } from "react";
import { cva, type VariantProps } from "class-variance-authority";
import { route } from "@/lib/categories";
import { cn } from "@/lib/cn";

const tag = cva("inline-flex w-fit items-center gap-1.5 rounded-sm px-1.5 py-0.5 text-xs font-bold whitespace-nowrap [&_svg]:size-3.5", {
  variants: {
    tone: {
      plain: "bg-sunken text-ink",
      good: "bg-good-soft text-good",
      warn: "bg-warn-soft text-warn",
      bad: "bg-bad-soft text-bad",
      info: "bg-info-soft text-info",
    },
  },
  defaultVariants: { tone: "plain" },
});
export type Tone = NonNullable<VariantProps<typeof tag>["tone"]>;

export function Tag({ tone, icon, className, children }: { tone?: Tone; icon?: ReactNode; className?: string; children: ReactNode }) {
  return <span className={cn(tag({ tone }), className)}>{icon}{children}</span>;
}

/** The sign of a category: its two letters on its line colour. */
export function RouteSign({ category, size = "md", className }: { category: string; size?: "sm" | "md" | "lg"; className?: string }) {
  const { code, color } = route(category);
  return (
    <span
      aria-hidden
      style={{ background: color }}
      className={cn(
        "inline-grid shrink-0 place-items-center rounded-md font-extrabold tracking-tight text-[var(--on-route)] select-none",
        { sm: "h-6 w-8 text-xs", md: "h-8 w-10 text-base", lg: "h-12 w-15 text-xl" }[size],
        className,
      )}
    >
      <span className="translate-y-[0.06em]">{code}</span>
    </span>
  );
}

export function Category({ name, className }: { name: string; className?: string }) {
  return (
    <span className={cn("inline-flex items-center gap-2 text-sm", className)}>
      <RouteSign category={name} size="sm" />
      {name}
    </span>
  );
}

const LEVELS = ["beginner", "intermediate", "advanced"];
/** Filled stops show the level; the word says it. */
export function Difficulty({ level }: { level: string }) {
  const steps = LEVELS.indexOf(level) + 1;
  return (
    <span className="inline-flex items-center gap-1.5 text-sm whitespace-nowrap">
      <span aria-hidden className="flex items-center">
        {LEVELS.map((name, index) => (
          <span key={name} className="flex items-center">
            {index > 0 ? <span className={cn("h-0.5 w-1", index < steps ? "bg-ink" : "bg-line-strong")} /> : null}
            <span className={cn("size-2 rounded-full border-2", index < steps ? "border-ink bg-ink" : "border-line-strong")} />
          </span>
        ))}
      </span>
      {level.charAt(0).toUpperCase() + level.slice(1)}
    </span>
  );
}
