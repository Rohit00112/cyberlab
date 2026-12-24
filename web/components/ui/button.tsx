import Link from "next/link";
import type { ComponentProps, ReactNode } from "react";
import { cva, type VariantProps } from "class-variance-authority";
import { LoaderCircle } from "lucide-react";
import { cn } from "@/lib/cn";

const styles = cva(
  "inline-flex shrink-0 items-center justify-center gap-2 rounded-md border font-bold whitespace-nowrap transition-colors select-none disabled:cursor-not-allowed disabled:opacity-55 aria-busy:cursor-progress [&_svg]:size-4 [&_svg]:shrink-0",
  {
    variants: {
      variant: {
        primary: "border-transparent bg-signal text-on-signal enabled:hover:bg-signal-hover [a&]:hover:bg-signal-hover",
        secondary: "border-line-strong bg-surface text-ink enabled:hover:bg-sunken [a&]:hover:bg-sunken",
        quiet: "border-transparent bg-transparent text-ink enabled:hover:bg-sunken [a&]:hover:bg-sunken",
        danger: "border-bad bg-surface text-bad enabled:hover:bg-bad-soft",
      },
      size: { sm: "h-8 px-2.5 text-sm", md: "h-10 px-4 text-base", lg: "h-12 px-6 text-lg" },
      square: { true: "aspect-square px-0" },
    },
    defaultVariants: { variant: "secondary", size: "md" },
  },
);
type Look = VariantProps<typeof styles>;

export function Button({
  variant, size, square, busy = false, className, children, disabled, type = "button", ...props
}: ComponentProps<"button"> & Look & { busy?: boolean }) {
  return (
    <button type={type} className={cn(styles({ variant, size, square }), className)} disabled={disabled || busy} aria-busy={busy || undefined} {...props}>
      {busy ? <LoaderCircle className="animate-spin" aria-hidden /> : null}
      {busy && square ? null : children}
    </button>
  );
}

export function LinkButton({ variant, size, square, className, ...props }: ComponentProps<typeof Link> & Look & { children: ReactNode }) {
  return <Link className={cn(styles({ variant, size, square }), className)} {...props} />;
}
