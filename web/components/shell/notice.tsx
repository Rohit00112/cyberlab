import Link from "next/link";
import type { ReactNode } from "react";
import { Logo } from "@/components/shell/logo";

/** A page with one message and one way on. */
export function Notice({ title, children, action }: { title: string; children: ReactNode; action: ReactNode }) {
  return (
    <main className="mx-auto flex min-h-dvh max-w-lg flex-col px-5 py-6">
      <Link href="/" className="w-fit rounded-md"><Logo /></Link>
      <div className="my-auto border-l-8 border-signal py-2 pl-6">
        <h1>{title}</h1>
        <p className="mt-3 text-muted">{children}</p>
        <div className="mt-6">{action}</div>
      </div>
    </main>
  );
}
