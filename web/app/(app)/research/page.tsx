import type { Metadata } from "next";
import { ResearchPage } from "@/features/research/research-pages";
import { Guard } from "@/lib/auth/session";

export const metadata: Metadata = { title: "Research" };

export default function Page() {
  return (
    <Guard need="analytics.research">
      <ResearchPage />
    </Guard>
  );
}
