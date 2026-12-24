import { cn } from "@/lib/cn";

export function Logo({ className }: { className?: string }) {
  return (
    <span className={cn("inline-flex items-center gap-2.5 font-extrabold tracking-tight", className)}>
      <svg viewBox="0 0 32 32" aria-hidden className="size-8 shrink-0">
        <rect width="32" height="32" rx="5" fill="#1b232b" />
        <path d="M8 23V13a4 4 0 0 1 4-4h12" fill="none" stroke="#ffc72c" strokeWidth="3.75" strokeLinecap="round" />
        <path d="M14 23v-4a4 4 0 0 1 4-4h6" fill="none" stroke="#ffffff" strokeOpacity="0.45" strokeWidth="2.5" strokeLinecap="round" />
        <circle cx="8" cy="23" r="3.25" fill="#1b232b" stroke="#ffffff" strokeWidth="2.25" />
        <circle cx="24" cy="9" r="3.25" fill="#ffc72c" stroke="#1b232b" strokeWidth="1.5" />
      </svg>
      <span className="text-lg leading-none">Rangeway</span>
    </span>
  );
}
