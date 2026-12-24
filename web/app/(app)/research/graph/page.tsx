import type { Metadata } from "next";
import { GraphPage } from "@/features/research/graph-page";
import { Guard } from "@/lib/auth/session";

export const metadata: Metadata = { title: "Knowledge graph" };

export default function Page() {
  return (
    <Guard need="analytics.research">
      <GraphPage />
    </Guard>
  );
}
