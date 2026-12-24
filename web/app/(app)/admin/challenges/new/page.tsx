import type { Metadata } from "next";
import { NewChallenge } from "@/features/manage/challenges";
import { Guard } from "@/lib/auth/session";

export const metadata: Metadata = { title: "New challenge" };

export default function Page() {
  return (
    <Guard need="challenge.create">
      <NewChallenge />
    </Guard>
  );
}
