import type { Metadata } from "next";
import { ManageCompetition } from "@/features/manage/competitions";
import { Guard } from "@/lib/auth/session";

export const metadata: Metadata = { title: "Manage a competition" };

export default async function Page({ params }: PageProps<"/admin/competitions/[id]">) {
  return (
    <Guard need="competition.manage">
      <ManageCompetition id={(await params).id} />
    </Guard>
  );
}
