"use client";
import Link from "next/link";
import { usePathname } from "next/navigation";
import { useEffect, useRef, useState, type ReactNode } from "react";
import { LogOut, Menu as MenuIcon, Monitor, Moon, Sun, UserRound } from "lucide-react";
import { Logo } from "@/components/shell/logo";
import { GROUPS, MAIN, isHere, type Destination } from "@/components/shell/nav";
import { Button } from "@/components/ui/button";
import { Dialog } from "@/components/ui/dialog";
import { Menu, MenuItem } from "@/components/ui/menu";
import { Skeleton } from "@/components/ui/states";
import { toast } from "@/components/ui/toast";
import { NotificationBell } from "@/features/notifications/bell";
import { api } from "@/lib/api/client";
import { SessionProvider, useCan, usePerson } from "@/lib/auth/session";
import { cn } from "@/lib/cn";
import { applyTheme } from "@/lib/theme";

function NavLink({ to, path, onFollow }: { to: Destination; path: string; onFollow?: () => void }) {
  const here = isHere(path, to.href);
  return (
    <Link
      href={to.href}
      onClick={onFollow}
      aria-current={here ? "page" : undefined}
      className={cn(
        "flex h-9 items-center gap-3 rounded-md px-3 text-base transition-colors max-lg:h-11",
        here ? "bg-signal font-bold text-on-signal" : "hover:bg-sunken",
      )}
    >
      <to.icon aria-hidden className="size-4.5 shrink-0" />
      {to.label}
    </Link>
  );
}

function Navigation({ onFollow }: { onFollow?: () => void }) {
  const path = usePathname();
  const can = useCan();
  return (
    <nav aria-label="Main" className="grid gap-5">
      {GROUPS.map(({ label, items }) => {
        const open = items.filter((item) => can(item.need));
        if (open.length === 0) return null;
        return (
          <div key={label}>
            <h2 className="mb-1 px-3 text-sm font-normal tracking-normal text-muted">{label}</h2>
            <ul className="grid gap-0.5">
              {open.map((item) => <li key={item.href}><NavLink to={item} path={path} onFollow={onFollow} /></li>)}
            </ul>
          </div>
        );
      })}
    </nav>
  );
}

export async function signOut() {
  // The API writes the audit record. Signing out works without it.
  await api.POST("/api/v1/auth/logout").catch(() => {});
  const response = await fetch("/auth/logout", { method: "POST" }).catch(() => null);
  if (response?.ok) window.location.replace("/");
  else toast.bad("You are still signed in. Check your connection, then sign out again.");
}

function AccountMenu() {
  const { display_name, email, roles } = usePerson();
  return (
    <Menu trigger={<Button variant="quiet" square aria-label="Account"><UserRound aria-hidden className="size-5!" /></Button>}>
      <div className="mb-1 max-w-64 border-b border-line px-2.5 pt-1 pb-2.5">
        <p className="truncate font-bold">{display_name ?? "No name"}</p>
        <p className="truncate text-sm text-muted">{email}</p>
        <p className="text-sm text-muted">{roles.map((role) => role.replaceAll("_", " ")).join(", ")}</p>
      </div>
      <MenuItem render={<Link href="/profile" />}><UserRound aria-hidden />Profile</MenuItem>
      <MenuItem onClick={() => applyTheme("light")}><Sun aria-hidden />Light theme</MenuItem>
      <MenuItem onClick={() => applyTheme("dark")}><Moon aria-hidden />Dark theme</MenuItem>
      <MenuItem onClick={() => applyTheme("system")}><Monitor aria-hidden />Theme of the device</MenuItem>
      <MenuItem onClick={() => void signOut()} className="mt-1 border-t border-line pt-2.5"><LogOut aria-hidden />Sign out</MenuItem>
    </Menu>
  );
}

function BottomBar({ onMore }: { onMore: () => void }) {
  const path = usePathname();
  const can = useCan();
  const items = GROUPS.flatMap((group) => group.items).filter((item) => MAIN.includes(item.href) && can(item.need));
  const tile = "flex flex-auto flex-col items-center justify-center gap-0.5 rounded-md px-1.5 text-xs";
  return (
    <nav aria-label="Main destinations" className="fixed inset-x-0 bottom-0 z-30 flex gap-0.5 border-t border-line bg-surface px-1.5 pt-1.5 pb-[max(0.375rem,env(safe-area-inset-bottom))] md:hidden">
      {items.map(({ href, label, icon: Icon }) => {
        const here = isHere(path, href);
        return (
          <Link key={href} href={href} aria-current={here ? "page" : undefined} className={cn(tile, "h-12", here && "bg-signal font-bold text-on-signal")}>
            <Icon aria-hidden className="size-5" />
            {label}
          </Link>
        );
      })}
      <button type="button" onClick={onMore} className={cn(tile, "h-12")}>
        <MenuIcon aria-hidden className="size-5" />
        More
      </button>
    </nav>
  );
}

function Frame({ children }: { children: ReactNode }) {
  const [open, setOpen] = useState(false);
  const path = usePathname();
  const main = useRef<HTMLElement>(null);
  const first = useRef(true);
  // After a navigation, a screen reader starts at the new page.
  useEffect(() => {
    if (first.current) first.current = false;
    else main.current?.focus({ preventScroll: true });
  }, [path]);
  return (
    <>
      <a href="#main" className="sr-only rounded-md bg-signal px-4 py-2 font-bold text-on-signal focus:not-sr-only focus:fixed focus:top-3 focus:left-3 focus:z-50">
        Skip to the content
      </a>
      <div className="lg:grid lg:grid-cols-[15.5rem_minmax(0,1fr)]">
        <aside aria-label="Sidebar" className="sticky top-0 hidden h-dvh overflow-y-auto border-r border-line bg-surface px-3 pt-4 pb-8 lg:block">
          <Link href="/dashboard" className="mb-6 flex h-10 w-fit items-center rounded-md px-2"><Logo /></Link>
          <Navigation />
        </aside>
        <div className="min-w-0">
          <header className="sticky top-0 z-30 flex h-14 items-center gap-1 border-b border-line bg-surface px-3 lg:justify-end lg:px-6">
            <Button variant="quiet" square aria-label="Open the menu" className="max-md:hidden lg:hidden" onClick={() => setOpen(true)}>
              <MenuIcon aria-hidden className="size-5!" />
            </Button>
            <Link href="/dashboard" className="mr-auto flex h-10 items-center rounded-md px-1 lg:hidden"><Logo /></Link>
            <NotificationBell />
            <AccountMenu />
          </header>
          <main ref={main} id="main" tabIndex={-1} className="mx-auto w-full max-w-6xl px-4 pt-6 pb-28 outline-none sm:px-6 sm:pt-8 md:pb-16">
            {children}
          </main>
        </div>
      </div>
      <BottomBar onMore={() => setOpen(true)} />
      <Dialog open={open} onOpenChange={setOpen} title="Menu" placement="side"><Navigation onFollow={() => setOpen(false)} /></Dialog>
    </>
  );
}

function Waiting() {
  return (
    <div role="status" aria-label="Loading" className="lg:grid lg:grid-cols-[15.5rem_minmax(0,1fr)]">
      <div className="hidden h-dvh border-r border-line bg-surface px-5 py-5 lg:block"><Logo /></div>
      <div>
        <div className="h-14 border-b border-line bg-surface px-4 py-3 lg:invisible"><Logo /></div>
        <div className="mx-auto grid max-w-6xl gap-4 px-4 pt-8 sm:px-6">
          <Skeleton className="h-9 w-64" />
          <Skeleton className="h-24" />
          <Skeleton className="h-64" />
        </div>
      </div>
    </div>
  );
}

export function AppShell({ children }: { children: ReactNode }) {
  return <SessionProvider loading={<Waiting />}><Frame>{children}</Frame></SessionProvider>;
}
