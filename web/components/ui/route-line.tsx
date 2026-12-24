import Link from "next/link";
import type { ReactNode } from "react";
import { Check } from "lucide-react";
import { cn } from "@/lib/cn";

export interface Stop {
  key: string;
  label: ReactNode;
  detail?: ReactNode;
  state: "done" | "current" | "ahead" | "failed";
  href?: string;
}
const SPOKEN = { done: "Done: ", current: "Current: ", ahead: "Ahead: ", failed: "Stopped here: " };

/**
 * The signature of the interface: a sequence drawn as stops on a line. Used only for real sequences:
 * learning paths, the phases of a competition and the start of a lab.
 */
export function RouteLine({ stops, color = "var(--ink)", direction = "down", label }: {
  stops: Stop[]; color?: string; direction?: "down" | "across"; label: string;
}) {
  // On a phone the labels of a horizontal line would collide, so it always runs down there.
  const across = direction === "across";
  return (
    <ol aria-label={label} className={cn(across && "sm:grid sm:auto-cols-fr sm:grid-flow-col")}>
      {stops.map((stop, index) => {
        const { key, state, href, detail } = stop;
        const last = index === stops.length - 1;
        const travelled = state === "done";
        const text = (
          <>
            <span className="sr-only">{SPOKEN[state]}</span>
            {stop.label}
          </>
        );
        return (
          <li key={key} aria-current={state === "current" ? "step" : undefined} className={cn("relative min-h-14 pb-5 pl-11 last:min-h-0 last:pb-0", across && "sm:min-h-0 sm:pt-8 sm:pr-3 sm:pb-0 sm:pl-0")}>
            {last ? null : (
              <span
                aria-hidden
                style={travelled ? { background: color } : undefined}
                className={cn(
                  "absolute top-3 left-[9px] h-full w-1.5",
                  !travelled && "bg-line-strong",
                  across && "sm:top-[9px] sm:left-[11px] sm:h-1.5 sm:w-full",
                )}
              />
            )}
            <span
              aria-hidden
              style={{ borderColor: state === "ahead" ? "var(--line-strong)" : state === "failed" ? "var(--bad)" : color }}
              className={cn(
                "absolute top-0.5 left-0 grid size-6 place-items-center rounded-full border-4 bg-surface",
                across && "sm:top-0",
                state === "current" && "bg-signal",
              )}
            >
              {state === "done" ? <Check className="size-3.5" strokeWidth={4} /> : null}
            </span>
            <div className={cn("min-w-0 pt-0.5 leading-tight", across && "sm:pt-0 sm:text-sm", state === "ahead" && "text-muted")}>
              {href ? (
                <Link href={href} className="link font-bold">{text}</Link>
              ) : (
                <span className={cn(state !== "ahead" && "font-bold")}>{text}</span>
              )}
              {detail ? <div className="mt-1 text-sm font-normal text-muted">{detail}</div> : null}
            </div>
          </li>
        );
      })}
    </ol>
  );
}
