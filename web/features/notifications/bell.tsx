"use client";
import Link from "next/link";
import { useEffect } from "react";
import { Popover } from "@base-ui/react/popover";
import { Bell } from "lucide-react";
import { Button } from "@/components/ui/button";
import { floating } from "@/components/ui/menu";
import { Load, Skeleton } from "@/components/ui/states";
import { toast } from "@/components/ui/toast";
import { api, ok } from "@/lib/api/client";
import { refresh, useAction, useApi } from "@/lib/api/hooks";
import { follow } from "@/lib/api/stream";
import { SignedOut } from "@/lib/auth/token";
import { cn } from "@/lib/cn";
import { moment } from "@/lib/format";

/** New messages arrive over a stream. When it breaks, it is opened again with growing pauses. */
function useNewMessages() {
  useEffect(() => {
    const stop = new AbortController();
    void (async () => {
      for (let pause = 1000; !stop.signal.aborted; pause = Math.min(pause * 2, 60_000)) {
        const since = Date.now();
        try {
          await follow("/notifications/stream", (data) => {
            const { title, body } = data as { title?: string; body?: string };
            if (title) toast.info(title, body);
            if (title) void refresh("/notifications", "/announcements");
          }, stop.signal);
        } catch (error) {
          if (stop.signal.aborted || error instanceof SignedOut) return;
        }
        if (Date.now() - since > 30_000) pause = 1000;
        await new Promise((resolve) => setTimeout(resolve, pause));
      }
    })();
    return () => stop.abort();
  }, []);
}

export function NotificationBell() {
  useNewMessages();
  const list = useApi("/api/v1/notifications", { query: { limit: 10 } }, { refreshInterval: 300_000 });
  const { run } = useAction();
  const unread = list.data?.unread_count ?? 0;
  const read = (id: string) =>
    void run(() => ok(api.POST("/api/v1/notifications/{notification_id}/read", { params: { path: { notification_id: id } } })), { refresh: ["/notifications"] });
  return (
    <Popover.Root>
      <Popover.Trigger render={<Button variant="quiet" square className="relative" aria-label={unread ? `Notifications, ${unread} unread` : "Notifications"} />}>
        <Bell aria-hidden className="size-5!" />
        {unread > 0 ? (
          <span aria-hidden className="nums absolute top-0.5 right-0.5 grid h-4.5 min-w-4.5 place-items-center rounded-full bg-signal px-1 text-xs leading-none font-extrabold text-on-signal">
            {unread > 9 ? "9+" : unread}
          </span>
        ) : null}
      </Popover.Trigger>
      <Popover.Portal>
        <Popover.Positioner align="end" sideOffset={6} className="z-50">
          <Popover.Popup className={cn(floating, "w-[min(24rem,calc(100vw-1.5rem))]")}>
            <Popover.Title className="border-b border-line px-4 py-3 text-base font-bold">Notifications</Popover.Title>
            <Load from={list} skeleton={<div className="grid gap-3 p-4"><Skeleton /><Skeleton /><Skeleton /></div>}>
              {({ items }) =>
                items.length === 0 ? <p className="px-4 py-8 text-center text-muted">Nothing new. Announcements and lab messages appear here.</p> : (
                  <ul className="max-h-[60dvh] divide-y divide-line overflow-y-auto">
                    {items.map((item) => (
                      <li key={item.id} className={cn("px-4 py-3", !item.is_read && "border-l-4 border-l-signal")}>
                        <div className="flex items-start justify-between gap-3">
                          <p className="text-sm font-bold">
                            {item.link?.startsWith("/") ? <Link href={item.link} className="link">{item.title}</Link> : item.title}
                          </p>
                          {item.is_read ? null : (
                            <button type="button" onClick={() => read(item.id)} className="link shrink-0 text-sm">Mark as read</button>
                          )}
                        </div>
                        <p className="mt-0.5 line-clamp-3 text-sm whitespace-pre-line text-muted">{item.body}</p>
                        <time dateTime={item.created_at} className="mt-1 block text-xs text-muted">{moment(item.created_at)}</time>
                      </li>
                    ))}
                  </ul>
                )
              }
            </Load>
            <Popover.Close render={<Link href="/announcements" />} nativeButton={false} className="link block border-t border-line px-4 py-3 text-sm">All announcements</Popover.Close>
          </Popover.Popup>
        </Popover.Positioner>
      </Popover.Portal>
    </Popover.Root>
  );
}
