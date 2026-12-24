import type { Metadata } from "next";
import { ExperimentsPage } from "@/features/research/research-pages";
import { Guard } from "@/lib/auth/session";

export const metadata: Metadata = { title: "Experiments" };

export default function Page() {
  return (
    <Guard need="analytics.research">
      <ExperimentsPage />
    </Guard>
  );
}
