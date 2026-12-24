import type { Metadata } from "next";
import { ManageCompetitions } from "@/features/manage/competitions";
import { Guard } from "@/lib/auth/session";

export const metadata: Metadata = { title: "Run competitions" };

export default function Page() {
  return (
    <Guard need="competition.manage">
      <ManageCompetitions />
    </Guard>
  );
}
