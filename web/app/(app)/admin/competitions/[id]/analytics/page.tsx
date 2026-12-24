import type { Metadata } from "next";
import { CompetitionStatistics } from "@/features/manage/competitions";
import { Guard } from "@/lib/auth/session";

export const metadata: Metadata = { title: "Statistics of a competition" };

export default async function Page({ params }: PageProps<"/admin/competitions/[id]/analytics">) {
  return (
    <Guard need="analytics.view">
      <CompetitionStatistics id={(await params).id} />
    </Guard>
  );
}
