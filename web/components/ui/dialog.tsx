"use client";
import { useRef, type ReactNode } from "react";
import { Dialog as Base } from "@base-ui/react/dialog";
import { X } from "lucide-react";
import { Button } from "@/components/ui/button";
import { cn } from "@/lib/cn";

interface Props {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  title: ReactNode;
  description?: ReactNode;
  children?: ReactNode;
  footer?: ReactNode;
  className?: string;
  /** `side` slides in from the left and is used for navigation. */
  placement?: "center" | "side";
}

export function Dialog({ open, onOpenChange, title, description, children, footer, className, placement = "center" }: Props) {
  const popup = useRef<HTMLDivElement>(null);
  return (
    <Base.Root open={open} onOpenChange={onOpenChange}>
      <Base.Portal>
        <Base.Backdrop className="fixed inset-0 z-50 bg-black/50 transition-opacity data-ending-style:opacity-0 data-starting-style:opacity-0" />
        <Base.Popup
          ref={popup}
          initialFocus={popup}
          className={cn(
            "fixed z-50 flex flex-col bg-raised shadow-float outline-none transition-[opacity,translate] duration-180 ease-out data-ending-style:opacity-0 data-starting-style:opacity-0",
            placement === "center"
              ? "inset-x-0 bottom-0 max-h-[92dvh] rounded-t-lg data-starting-style:translate-y-4 sm:inset-x-auto sm:top-1/2 sm:bottom-auto sm:left-1/2 sm:max-h-[86dvh] sm:w-[min(34rem,calc(100vw-2rem))] sm:-translate-1/2 sm:rounded-lg sm:data-starting-style:-translate-y-[48%]"
              : "inset-y-0 left-0 w-[min(20rem,88vw)] data-ending-style:-translate-x-8 data-starting-style:-translate-x-8",
            className,
          )}
        >
          <header className="flex items-start justify-between gap-4 border-b border-line px-5 py-4">
            <div className="min-w-0">
              <Base.Title className="text-lg font-extrabold">{title}</Base.Title>
              {description ? <Base.Description className="mt-1 text-sm text-muted">{description}</Base.Description> : null}
            </div>
            <Base.Close render={<Button variant="quiet" size="sm" square aria-label="Close" className="-mt-0.5 -mr-1.5" />}>
              <X aria-hidden />
            </Base.Close>
          </header>
          {children ? <div className="min-h-0 flex-1 overflow-y-auto px-5 py-4">{children}</div> : null}
          {footer ? <footer className="flex flex-wrap justify-end gap-2 border-t border-line px-5 py-3">{footer}</footer> : null}
        </Base.Popup>
      </Base.Portal>
    </Base.Root>
  );
}

/** Asks before something that cannot be undone. The button repeats the action in words. */
export function Confirm({ open, onOpenChange, title, children, action, busy, onConfirm }: {
  open: boolean; onOpenChange: (open: boolean) => void; title: string; children: ReactNode; action: string; busy?: boolean; onConfirm: () => void;
}) {
  return (
    <Dialog
      open={open}
      onOpenChange={onOpenChange}
      title={title}
      footer={
        <>
          <Button onClick={() => onOpenChange(false)}>Cancel</Button>
          <Button variant="danger" busy={busy} onClick={onConfirm}>{action}</Button>
        </>
      }
    >
      {children}
    </Dialog>
  );
}
