import type { Metadata } from "next";
import { AnalyticsPage } from "@/features/analytics/analytics-page";
import { Guard } from "@/lib/auth/session";

export const metadata: Metadata = { title: "Analytics" };

export default function Page() {
  return (
    <Guard need="analytics.view">
      <AnalyticsPage />
    </Guard>
  );
}
