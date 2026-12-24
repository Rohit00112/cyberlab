import type { Metadata } from "next";
import { ManageAnnouncements } from "@/features/manage/content";
import { Guard } from "@/lib/auth/session";

export const metadata: Metadata = { title: "Announce" };

export default function Page() {
  return (
    <Guard need="competition.manage">
      <ManageAnnouncements />
    </Guard>
  );
}
