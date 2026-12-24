"use client";
import { Toast as Base } from "@base-ui/react/toast";
import { CircleAlert, CircleCheck, X } from "lucide-react";

const manager = Base.createToastManager();
export const toast = {
  good: (title: string) => void manager.add({ title, type: "good", timeout: 5000 }),
  bad: (title: string) => void manager.add({ title, type: "bad", timeout: 9000, priority: "high" }),
  info: (title: string, description?: string) => void manager.add({ title, description, type: "info", timeout: 7000 }),
};

function List() {
  const { toasts } = Base.useToastManager();
  return toasts.map((item) => (
    <Base.Root
      key={item.id}
      toast={item}
      swipeDirection={["right", "down"]}
      className="pointer-events-auto rounded-lg border-l-4 border-line-strong bg-raised shadow-float transition-[opacity,translate] duration-180 data-ending-style:opacity-0 data-starting-style:translate-y-2 data-starting-style:opacity-0 data-[type=bad]:border-bad data-[type=good]:border-good"
    >
      <Base.Content className="flex items-start gap-3 px-4 py-3">
        {item.type === "bad" ? <CircleAlert aria-hidden className="mt-0.5 size-5 shrink-0 text-bad" /> : null}
        {item.type === "good" ? <CircleCheck aria-hidden className="mt-0.5 size-5 shrink-0 text-good" /> : null}
        <div className="min-w-0 flex-1">
          <Base.Title className="text-sm font-bold break-words" />
          <Base.Description className="mt-0.5 line-clamp-3 text-sm text-muted" />
        </div>
        <Base.Close aria-label="Dismiss" className="-mr-1 rounded-md p-1 text-muted hover:bg-sunken hover:text-ink">
          <X aria-hidden className="size-4" />
        </Base.Close>
      </Base.Content>
    </Base.Root>
  ));
}

export function Toasts() {
  return (
    <Base.Provider toastManager={manager} limit={3}>
      <Base.Portal>
        <Base.Viewport className="pointer-events-none fixed inset-x-3 bottom-20 z-[60] flex flex-col gap-2 sm:left-auto sm:w-96 md:right-5 md:bottom-5">
          <List />
        </Base.Viewport>
      </Base.Portal>
    </Base.Provider>
  );
}
