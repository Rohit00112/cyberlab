import type { Metadata } from "next";
import { ManageChallenges } from "@/features/manage/challenges";
import { Guard } from "@/lib/auth/session";

export const metadata: Metadata = { title: "Edit challenges" };

export default function Page() {
  return (
    <Guard need="challenge.edit">
      <ManageChallenges />
    </Guard>
  );
}
