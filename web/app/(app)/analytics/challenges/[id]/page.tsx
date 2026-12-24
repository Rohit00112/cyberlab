import type { Metadata } from "next";
import { ChallengeAnalyticsPage } from "@/features/analytics/details";
import { Guard } from "@/lib/auth/session";

export const metadata: Metadata = { title: "Analytics of a challenge" };

export default async function Page({ params }: PageProps<"/analytics/challenges/[id]">) {
  return (
    <Guard need="analytics.view">
      <ChallengeAnalyticsPage id={(await params).id} />
    </Guard>
  );
}
