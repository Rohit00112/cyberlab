import type { Metadata } from "next";
import { Notice } from "@/components/shell/notice";

export const metadata: Metadata = { title: "Sign-in failed" };

export default async function SignInError({ searchParams }: { searchParams: Promise<{ reason?: string }> }) {
  const unavailable = (await searchParams).reason === "unavailable";
  return (
    <Notice
      title={unavailable ? "Sign-in is not available" : "You were not signed in"}
      // A normal link: this address starts the sign-in and is not a page of the website.
      action={<a href="/auth/login" className="inline-flex h-10 items-center rounded-md bg-signal px-4 font-bold text-on-signal hover:bg-signal-hover">Sign in</a>}
    >
      {unavailable
        ? "The sign-in service does not answer. Wait a few minutes, then try again. Tell your lab administrator if it continues."
        : "The sign-in did not finish. This happens when it takes longer than ten minutes or when it is cancelled. Start again."}
    </Notice>
  );
}
