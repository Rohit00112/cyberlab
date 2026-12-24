import { cn } from "@/lib/cn";

export function Logo({ className }: { className?: string }) {
  return (
    <span className={cn("inline-flex items-center gap-2.5 font-extrabold tracking-tight", className)}>
      <svg viewBox="0 0 32 32" aria-hidden className="size-8 shrink-0">
        <rect width="32" height="32" rx="5" fill="#1b232b" />
        <path d="M7 22V10h10a5 5 0 0 1 5 5v7" fill="none" stroke="#ffc72c" strokeWidth="4" />
        <g fill="#1b232b" stroke="#fff" strokeWidth="2.5">
          <circle cx="7" cy="22" r="4" />
          <circle cx="22" cy="22" r="4" />
        </g>
      </svg>
      <span className="text-lg leading-none">IIC CyberLab</span>
    </span>
  );
}
