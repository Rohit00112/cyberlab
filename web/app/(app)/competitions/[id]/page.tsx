import type { Metadata } from "next";
import { CompetitionPage } from "@/features/competitions/competition-page";

export const metadata: Metadata = { title: "Competition" };

export default async function Page({ params }: PageProps<"/competitions/[id]">) {
  return <CompetitionPage id={(await params).id} />;
}
