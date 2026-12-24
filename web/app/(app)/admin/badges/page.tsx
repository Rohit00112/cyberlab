import type { Metadata } from "next";
import { ManageBadges } from "@/features/manage/content";
import { Guard } from "@/lib/auth/session";

export const metadata: Metadata = { title: "Edit badges" };

export default function Page() {
  return (
    <Guard need="badge.manage">
      <ManageBadges />
    </Guard>
  );
}
