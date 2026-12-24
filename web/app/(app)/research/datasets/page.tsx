import type { Metadata } from "next";
import { DatasetsPage } from "@/features/research/research-pages";
import { Guard } from "@/lib/auth/session";

export const metadata: Metadata = { title: "Datasets" };

export default function Page() {
  return (
    <Guard need="analytics.research">
      <DatasetsPage />
    </Guard>
  );
}
