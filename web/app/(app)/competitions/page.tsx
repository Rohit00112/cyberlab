import type { Metadata } from "next";
import { CompetitionsPage } from "@/features/competitions/competitions-page";

export const metadata: Metadata = { title: "Competitions" };

export default function Page() {
  return <CompetitionsPage />;
}
