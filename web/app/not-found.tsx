import type { Metadata } from "next";
import { Notice } from "@/components/shell/notice";
import { LinkButton } from "@/components/ui/button";

export const metadata: Metadata = { title: "Page not found" };

export default function NotFound() {
  return (
    <Notice title="No stop at this address" action={<LinkButton href="/dashboard" variant="primary">Go to the dashboard</LinkButton>}>
      The page was moved, or the address has a mistake in it.
    </Notice>
  );
}
