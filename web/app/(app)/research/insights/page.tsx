import type { Metadata } from "next";
import { InsightsPage } from "@/features/research/research-pages";
import { Guard } from "@/lib/auth/session";

export const metadata: Metadata = { title: "Insights" };

export default function Page() {
  return (
    <Guard need="analytics.research">
      <InsightsPage />
    </Guard>
  );
}
